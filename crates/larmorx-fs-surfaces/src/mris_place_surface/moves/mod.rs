// SPDX-License-Identifier: Apache-2.0
//! One step of the vertices, one after the other, no face through another (`specs/freesurfer-mris-place-surface.md` §8.6).
//!
//! FreeSurfer keeps a table of the faces by the voxels they pass, takes a vertex's faces out, tests each at the vertex's new place against
//! the faces of the voxels it passes there, and lists them again. The answer is needed for every vertex, but nearly always it is "nothing
//! in the way": so what could be in the way is found first, for all faces at once ([`Closeby`]), from how far each vertex may go in this
//! step. What is left (a face in five has one such neighbour) is tested in FreeSurfer's way; and only two faces that do meet are asked
//! whether FreeSurfer's table would have shown one to the other ([`Tries::share_a_voxel`]).
//!
//! Nothing is missed: [`VERGE`] and [`is_tiny`] say why.

// (the lanes' loops go by the lanes' numbers: that is what the compiler makes one operation of)
#![allow(clippy::needless_range_loop)]

use std::cell::Cell;
use std::sync::atomic::{
    AtomicBool, AtomicU32,
    Ordering::{Acquire, Relaxed, Release},
};
use std::sync::{Mutex, PoisonError};

use larmorx_core::wide::{self, Kernel};
use larmorx_fs_surf::Mesh;
use larmorx_fs_surf::closeby::{Bounds, Closeby, Pair};
use larmorx_fs_surf::crossing::{
    Plane, TINY, Triangle, VERGE, Voxel, around, corners, is_tiny, share_a_corner, triangle_meets,
    voxels_as_wide, whole_voxels_as_wide,
};
use larmorx_fs_surf::lanes::{LANES, Many, Number, Triple, cross, less};
use larmorx_fs_surf::mesh::Corner;
use larmorx_fs_surf::shape::{Four, Shape};
use larmorx_fs_surf::threads::{each, filled, pieces};

mod plain;

/// What a program's step is like: the longest move of a vertex in one of them, and the width of the voxels of FreeSurfer's table, mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Rule {
    pub longest: f64,
    pub voxel: f32,
    /// Steps get shorter and shorter: the pairs of faces near each other are worth keeping from one to the next.
    pub short: bool,
}

impl Default for Rule {
    /// The placement's.
    fn default() -> Rule {
        Rule {
            // (a number of single precision)
            longest: 0.3f32.into(),
            voxel: 1.0,
            short: false,
        }
    }
}
/// The parts of the surface's box, per axis, whose insides do not see each other.
const PARTS: usize = 4;

/// The surface as the steps go through it: its vertices and faces numbered by where they lie. The file's numbers decide in which order the
/// vertices have their turns, but they tell nothing of who is near whom (two faces with numbers next to each other lie 50 mm apart in one of
/// recon-all's surfaces), and nearly all the time of a step goes into fetching what is near.
#[derive(Default)]
pub(crate) struct Layout {
    old_of: Vec<u32>,
    new_of: Vec<u32>,
    mesh: Option<Mesh>,
    /// Each vertex's neighbours in the file's order of its list, which counts where two of them stand too near.
    first: Vec<u32>,
    ring: Vec<u32>,
    still: Vec<bool>,
    /// The faces that were taken out of the surface. No table lists them, so they are in nobody's way; but the faces of a vertex that moves are
    /// tested all, these too.
    out: Vec<bool>,
}

impl Layout {
    /// For the next steps of the same surface, of which other vertices may stay now.
    fn renewed(self, s: &Shape) -> Layout {
        if self.mesh.is_none() {
            return Layout::new(s);
        }
        Layout {
            still: self
                .old_of
                .iter()
                .map(|&v| s.is_ripped(v as usize))
                .collect(),
            ..self
        }
    }

    fn new(s: &Shape) -> Layout {
        let n = s.vertices();
        let order = &s.mesh.arrangement(&s.at).order;
        let (old_of, new_of) = (order.old_of().to_vec(), order.new_of().to_vec());
        let mut faces: Vec<([u32; 3], bool)> = (s.mesh.faces().iter().enumerate())
            .map(|(k, f)| (f.map(|v| new_of[v as usize]), s.is_face_ripped(k)))
            .collect();
        faces.sort_unstable_by_key(|(f, _)| (f[0].min(f[1]).min(f[2]), *f));
        let (faces, out): (Vec<_>, Vec<_>) = faces.into_iter().unzip();
        let mut first = vec![0u32];
        let mut ring = Vec::with_capacity(6 * n);
        for &v in &old_of {
            ring.extend(
                s.rings
                    .within(v as usize, 1)
                    .iter()
                    .map(|&w| new_of[w as usize]),
            );
            first.push(ring.len() as u32);
        }
        Layout {
            still: old_of.iter().map(|&v| s.is_ripped(v as usize)).collect(),
            mesh: Some(Mesh::new(n, faces)),
            out,
            old_of,
            new_of,
            first,
            ring,
        }
    }

    fn faces(&self) -> &[[u32; 3]] {
        self.mesh.as_ref().map_or(&[], |m| m.faces())
    }

    #[inline(always)]
    fn star(&self, v: u32) -> &[Corner] {
        self.mesh
            .as_ref()
            .map_or(&[], |m| m.corners().of(v as usize))
    }

    #[inline(always)]
    fn around(&self, v: usize) -> &[u32] {
        &self.ring[self.first[v] as usize..self.first[v + 1] as usize]
    }

    /// A list by the file's numbers in this order, and back.
    fn arranged<T: Copy + Default + Send + Sync>(&self, of: &[T], threads: usize) -> Vec<T> {
        filled(threads, of.len(), |v| of[self.old_of[v] as usize])
    }

    fn restored<T: Copy>(&self, of: &[T]) -> Vec<T> {
        self.new_of.iter().map(|&v| of[v as usize]).collect()
    }
}

/// The tries of one step of the surface: FreeSurfer's table of the faces is filled once for all of them, so a second try finds some faces
/// where the first one had put them (FS-1862; the finished surfaces hang on it).
#[derive(Default)]
pub(crate) struct Tries {
    /// By this everything here is numbered, but `from`.
    layout: Layout,
    /// Where the vertices were when the step began, by the file's numbers and by the layout's.
    from: Vec<Four>,
    start: Vec<Four>,
    done: Vec<Try>,
    /// Each vertex's turn in the try under way; the last number for those that stay.
    turn: Vec<u32>,
    /// Closer than this two vertices do not come nearer.
    touching: f32,
    /// How long the moves are and how wide the table's voxels, for the next step.
    pub rule: Rule,
    /// FreeSurfer's way with the turns after a vertex turned away from its part (FS-1861).
    lost: bool,
    /// Such a vertex was met.
    away: bool,
    /// A face was not seen in the way, since the table had it where a try taken back had put it.
    unseen: AtomicBool,
    /// The pairs of faces near each other, for as long as no vertex has gone far.
    nearby: Option<Nearby>,
}

/// The pairs of faces that may meet while no vertex goes further than some way from where it was: found once for several steps, since finding
/// them costs half a step and most steps are a small part of the faces' distances.
struct Nearby {
    /// Where the vertices were, by the layout's numbers, and how far each may go from there, mm.
    at: Vec<Four>,
    room: f32,
    /// The pairs that nothing kept apart then, wherever within their room their corners go.
    pairs: Vec<Vec<Pair>>,
    /// The boxes the faces cannot leave.
    close: Closeby,
}

/// The pairs are found for this many of the present steps, and only while the steps are so short that no vertex goes further than the second
/// number, mm: else the pairs of one step are fewer, and found sooner.
const AHEAD: (f32, f32) = (6.0, 0.2);
/// The vertices that may have gone further all the same: their faces are asked about one by one.
const STRAYS: usize = 100;

impl Nearby {
    fn new(at: &[Four], faces: &[[u32; 3]], room: f32, threads: usize) -> Nearby {
        let boxes = filled(threads, faces.len(), |f| {
            around(&corners(at, &faces[f])).grown(room + VERGE)
        });
        let close = Closeby::new(&boxes, faces, threads);
        let anywhere: Vec<Way> = filled(threads, at.len(), |v| [at[v], [0.0, 0.0, 0.0, room]]);
        let tiny = vec![false; faces.len()];
        let pairs = close.pairs(faces, threads, |pairs, to| {
            wide::run(NotApart {
                pairs,
                faces,
                ways: &anywhere,
                tiny: &tiny,
                to,
            });
        });
        Nearby {
            at: at.to_vec(),
            room,
            pairs,
            close,
        }
    }

    /// The vertices that go further in this step than their room; none of it when they are many.
    fn strays(&self, paths: &[Way], threads: usize) -> Option<Vec<u32>> {
        // (with room for the rounding)
        let most = f64::from(self.room - 1e-4).powi(2) as f32;
        let mut found = vec![Vec::new(); paths.len().div_ceil(8192)];
        each(threads, pieces(&mut found, 1), |(k, to)| {
            let first = k * 8192;
            for (i, [p, o]) in paths[first..].iter().take(8192).enumerate() {
                let q = &self.at[first + i];
                let d = [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
                let e = [d[0] + o[0], d[1] + o[1], d[2] + o[2]];
                let square = |d: [f32; 3]| d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
                let far = square(d).max(square(e));
                // (one that may be turned aside: anywhere so far from where it is)
                let far = if o[3] > 0.0 {
                    (far.sqrt() + o[3]).powi(2)
                } else {
                    far
                };
                if far > most || far.is_nan() {
                    to[0].push((first + i) as u32);
                }
            }
        });
        let count = found.iter().map(Vec::len).sum::<usize>();
        (count <= STRAYS).then(|| found.concat())
    }

    /// The pairs that may meet in this step: `special` faces are those of a stray vertex and those of nearly no area, which every face in
    /// one of their voxels has to do with.
    fn pairs(
        &self,
        special: &[u32],
        boxes: &[Bounds],
        faces: &[[u32; 3]],
        voxel: f32,
        threads: usize,
        keep: &(impl Fn(&[Pair], &mut Vec<Pair>) + Sync),
    ) -> Vec<Vec<Pair>> {
        let mut found: Vec<Vec<Pair>> = vec![Vec::new(); self.pairs.len() + 1];
        let (own, rest) = found.split_at_mut(self.pairs.len());
        each(
            threads,
            self.pairs.iter().zip(own).collect(),
            |(pairs, to): (&Vec<Pair>, &mut Vec<Pair>)| keep(pairs, to),
        );
        let mut more = Vec::new();
        for (i, &f) in special.iter().enumerate() {
            let (b, own) = (&boxes[f as usize], &faces[f as usize]);
            let mut add = |g: u32| {
                let other = &faces[g as usize];
                if g != f && boxes[g as usize].meets(b) && !own.iter().any(|v| other.contains(v)) {
                    more.push([f, g]);
                }
            };
            // (a box here is that of a whole step; a tiny face's reaches to the ends of its voxels)
            self.close.around(&b.grown(voxel), |g| {
                if special.binary_search(&g).is_err() {
                    add(g);
                }
            });
            special[i + 1..].iter().for_each(|&g| add(g));
        }
        keep(&more, &mut rest[0]);
        found
    }
}

struct Try {
    turn: Vec<u32>,
    end: Vec<Four>,
}

const NEVER: u32 = u32::MAX;

impl Tries {
    /// For a surface on a volume whose three voxel sizes make `across` mm together.
    pub fn new(across: f64, lost: bool, layout: Layout, s: &Shape) -> Tries {
        Tries {
            layout: layout.renewed(s),
            lost,
            touching: (0.01 * across / 3.0).max(0.01) as f32,
            ..Tries::default()
        }
    }

    /// Where the vertices were when the last step began, and the layout for the next steps.
    pub fn into_start(self) -> (Vec<Four>, Layout) {
        (self.from, self.layout)
    }

    /// A new step from where the surface is.
    pub fn begin(&mut self, s: &Shape) {
        self.from.clone_from(&s.at);
        self.start = self.layout.arranged(&s.at, s.threads);
        self.done.clear();
    }

    /// The try just made is taken back: the vertices return to where they were.
    pub fn take_back(&mut self, s: &mut Shape) {
        self.done.push(Try {
            turn: std::mem::take(&mut self.turn),
            end: self.layout.arranged(&s.at, s.threads),
        });
        s.place(self.from.clone());
    }

    /// The voxels FreeSurfer's table lists face `f` in when vertex `now` has its turn; `t`: the face where it is now.
    fn voxels(&self, f: &[u32; 3], t: &Triangle, now: u32, list: &mut Vec<Voxel>) {
        let wide = self.rule.voxel.into();
        if self.done.is_empty() {
            voxels_as_wide(t, wide, list);
            return;
        }
        let mut old = Vec::new();
        let mut moved = |list: &mut Vec<Voxel>, turn: &[u32], before: u32, end: &Triangle| {
            let mut at = corners(&self.start, f);
            let mut order = [0, 1, 2];
            order.sort_unstable_by_key(|&k| turn[f[k] as usize]);
            for k in order {
                if turn[f[k] as usize] >= before {
                    break;
                }
                // taken out where it lies, listed where it comes to lie
                voxels_as_wide(&at, wide, &mut old);
                list.retain(|v| !old.contains(v));
                at[k] = end[k];
                voxels_as_wide(&at, wide, &mut old);
                for v in &old {
                    if !list.contains(v) {
                        list.push(*v);
                    }
                }
            }
        };
        voxels_as_wide(&corners(&self.start, f), wide, list);
        for t in &self.done {
            moved(list, &t.turn, NEVER, &corners(&t.end, f));
        }
        moved(list, &self.turn, self.turn[now as usize], t);
    }

    /// Whether the table shows face `g`, now at `u`, to a face at `t` that vertex `now` moves; `unseen`: it does not although it would,
    /// had no try been taken back.
    fn share_a_voxel(
        &self,
        t: &Triangle,
        g: &[u32; 3],
        u: &Triangle,
        now: u32,
        unseen: &Cell<bool>,
    ) -> bool {
        let (mut a, mut b) = (Vec::new(), Vec::new());
        let wide = self.rule.voxel.into();
        voxels_as_wide(t, wide, &mut a);
        self.voxels(g, u, now, &mut b);
        let shown = a.iter().any(|v| b.contains(v));
        if !shown && !self.done.is_empty() {
            voxels_as_wide(u, wide, &mut b);
            if a.iter().any(|v| b.contains(v)) {
                unseen.set(true);
            }
        }
        shown
    }

    /// Whether a vertex was turned away from its part (FS-1861).
    pub fn is_away(&self) -> bool {
        self.away
    }

    /// Whether two faces were moved through each other for that reason (FS-1862).
    pub fn is_blind(&self) -> bool {
        self.unseen.load(Relaxed)
    }

    /// A tiny face's whole voxels, wherever the table may list it: around `b`, its box in this try.
    fn whole_voxels(&self, f: &[u32; 3], b: Bounds) -> Bounds {
        let mut b = b.and(&around(&corners(&self.start, f)));
        for t in &self.done {
            // (a try moves its corners one by one)
            b = b.and(&around(&corners(&t.end, f)));
        }
        whole_voxels_as_wide(b, self.rule.voxel)
    }
}

/// The vertices' steps: `dt` times their pull, none longer than `longest`; the fourth number is the step's length.
fn steps(pull: &[Four], dt: f32, longest: f64, threads: usize) -> Vec<Four> {
    let mut o = vec![[0f32; 4]; pull.len()];
    each(threads, pieces(&mut o, 8192), |(first, to)| {
        for (o, d) in to.iter_mut().zip(&pull[first..]) {
            let e = [dt * d[0], dt * d[1], dt * d[2]];
            let long = f64::from(((e[0] * e[0] + e[1] * e[1]) + e[2] * e[2]).sqrt());
            let by = longest / long;
            let cut = long > longest;
            *o = [0, 1, 2, 3].map(|k| match k {
                3 => long.min(longest) as f32,
                k if cut => (f64::from(e[k]) * by) as f32,
                k => e[k],
            });
        }
    });
    o
}

/// The box between a vertex's place and where its step ends.
#[inline(always)]
fn way(p: &Four, o: &Four) -> Bounds {
    let q: [f32; 3] = std::array::from_fn(|k| p[k] + o[k]);
    Bounds {
        low: std::array::from_fn(|k| p[k].min(q[k])),
        high: std::array::from_fn(|k| p[k].max(q[k])),
    }
}

/// The vertices that may find a neighbour closer than `touching` when their turn comes. A neighbour is then where it was or where its step
/// ends, unless it is such a vertex itself, whose step may be turned aside.
fn tight(near: &Layout, at: &[Four], step: &[Four], touching: f32, threads: usize) -> Vec<bool> {
    let far = |v: usize, q: [f32; 3]| {
        let p = &at[v];
        let e = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
        (e[0] * e[0] + e[1] * e[1] + e[2] * e[2]).sqrt()
    };
    let close = touching + 1e-3;
    let mut tight = vec![false; step.len()];
    each(threads, pieces(&mut tight, 4096), |(first, tight)| {
        for (i, tight) in tight.iter_mut().enumerate() {
            let v = first + i;
            *tight = !near.still[v]
                && near.around(v).iter().any(|&w| {
                    let (q, o) = (&at[w as usize], &step[w as usize]);
                    far(v, [q[0], q[1], q[2]]) <= close
                        || far(v, [q[0] + o[0], q[1] + o[1], q[2] + o[2]]) <= close
                });
        }
    });
    let mut open: Vec<u32> = (0..step.len() as u32)
        .filter(|&v| tight[v as usize])
        .collect();
    while let Some(w) = open.pop() {
        let q = at[w as usize];
        for &v in near.around(w as usize) {
            let u = v as usize;
            if !tight[u]
                && !near.still[u]
                && far(u, [q[0], q[1], q[2]]) <= close + step[w as usize][3]
            {
                tight[u] = true;
                open.push(v);
            }
        }
    }
    tight
}

/// The order of the moves: part by part the vertices that see none of another part's, then the others, each list by number. The verge
/// grows with the distance `touching`, so with the volume's voxels (observed: 1.3 mm).
fn order(
    near: &Layout,
    ways: &[Bounds],
    touching: f32,
    threads: usize,
) -> (plain::Parts, Vec<Vec<u32>>) {
    let mut some = vec![Bounds::NONE; ways.len().div_ceil(8192)];
    each(threads, pieces(&mut some, 1), |(k, to)| {
        let ways = ways.chunks(8192).nth(k).unwrap_or_default();
        to[0] = ways.iter().fold(Bounds::NONE, |a, b| a.and(b));
    });
    let all = some.iter().fold(Bounds::NONE, |a, b| a.and(b));
    let long: [f32; 3] = std::array::from_fn(|k| (all.high[k] - all.low[k]) / PARTS as f32);
    let verge = long.map(|l| (f64::from(l) * 0.02) as f32 + touching);
    const NONE: u8 = 255;
    // the part a vertex stays in with its verge. A face's lowest and highest corners lie in one part when its vertices' do: the part of a
    // coordinate never falls as the coordinate grows
    let of = filled(threads, ways.len(), |v| {
        let b = &ways[v];
        let mut at = 0;
        let mut whole = true;
        for k in 0..3 {
            let side = |c: f32| {
                let c = (c - all.low[k]) / long[k];
                (c as i32).clamp(0, PARTS as i32 - 1) as u8
            };
            let (a, b) = (side(b.low[k] - verge[k]), side(b.high[k] + verge[k]));
            whole &= a == b;
            at = at * PARTS as u8 + a;
        }
        if whole { at } else { NONE }
    });
    // the list a vertex goes into: its part's when all of its faces lie in it, the last when not, none when it stays
    let cells = PARTS * PARTS * PARTS;
    let faces = near.faces();
    let list_of = filled(threads, ways.len(), |v| {
        let own = of[v];
        let inside = |c: &Corner| faces[c.face()].iter().all(|&w| of[w as usize] == own);
        if near.still[v] {
            NONE
        } else if own != NONE && near.star(v as u32).iter().all(inside) {
            own
        } else {
            cells as u8
        }
    });
    // (by the file's numbers)
    let mut some: Vec<Vec<Vec<u32>>> = Vec::new();
    some.resize_with(near.new_of.len().div_ceil(8192), Vec::new);
    each(threads, pieces(&mut some, 1), |(k, to)| {
        let mut lists: Vec<Vec<u32>> = vec![Vec::new(); cells + 1];
        for &v in near.new_of.chunks(8192).nth(k).unwrap_or_default() {
            let list = list_of[v as usize];
            if list != NONE {
                lists[usize::from(list)].push(v);
            }
        }
        to[0] = lists;
    });
    let mut lists: Vec<Vec<u32>> = vec![Vec::new(); cells + 1];
    each(threads, pieces(&mut lists, 4), |(first, lists)| {
        for (i, list) in lists.iter_mut().enumerate() {
            list.reserve(some.iter().map(|s| s[first + i].len()).sum());
            some.iter().for_each(|s| list.extend(&s[first + i]));
        }
    });
    let parts = plain::Parts {
        low: all.low,
        long,
        verge,
    };
    (parts, lists)
}

/// For each face, the faces that could be in its way.
struct Ahead {
    start: Vec<u32>,
    items: Vec<u32>,
}

impl Ahead {
    /// `out`: the faces that are in nobody's way.
    fn new(out: &[bool], pairs: &[Vec<Pair>]) -> Ahead {
        let both = |&[f, g]: &Pair| {
            [(f, g), (g, f)]
                .into_iter()
                .filter(|&(_, g)| !out[g as usize])
        };
        let mut start = vec![0u32; out.len() + 2];
        for (f, _) in pairs.iter().flatten().flat_map(both) {
            start[f as usize + 2] += 1;
        }
        for i in 2..start.len() {
            start[i] += start[i - 1];
        }
        let mut items = vec![0u32; start[start.len() - 1] as usize];
        for (f, g) in pairs.iter().flatten().flat_map(both) {
            let to = &mut start[f as usize + 1];
            items[*to as usize] = g;
            *to += 1;
        }
        start.pop();
        Ahead { start, items }
    }

    #[inline(always)]
    fn of(&self, f: usize) -> &[u32] {
        &self.items[self.start[f] as usize..self.start[f + 1] as usize]
    }
}

/// A vertex's place and its step, each with a fourth number: 0, and how far the vertex may end from there (for a step that may be turned
/// aside, whose own numbers are then 0).
type Way = [Four; 2];

/// Pairs of faces between which no plane stands for the whole step, wherever each corner is on its way.
struct NotApart<'a> {
    pairs: &'a [Pair],
    faces: &'a [[u32; 3]],
    ways: &'a [Way],
    tiny: &'a [bool],
    to: &'a mut Vec<Pair>,
}

const NOTHING: Triple<Many> = [Many([0.0; LANES]); 3];

#[inline(always)]
fn dot(a: &Triple<Many>, b: &Triple<Many>) -> Many {
    a[0].mul(b[0]).add(a[1].mul(b[1])).add(a[2].mul(b[2]))
}

/// The corners of up to sixteen things of `N` vertices: their places, their steps, and what the steps may add.
#[inline(always)]
fn gather<const N: usize>(
    ways: &[Way],
    corners: impl Iterator<Item = [u32; N]>,
) -> ([Triple<Many>; N], [Triple<Many>; N], [Many; N]) {
    let (mut at, mut by, mut more) = ([NOTHING; N], [NOTHING; N], [NOTHING[0]; N]);
    for (l, corners) in corners.enumerate().take(LANES) {
        for c in 0..N {
            let [p, o] = &ways[corners[c] as usize];
            for k in 0..3 {
                at[c][k].0[l] = p[k];
                by[c][k].0[l] = o[k];
            }
            more[c].0[l] = o[3];
        }
    }
    (at, by, more)
}

/// Which faces cannot lose their area in this step, whichever of their corners have moved.
struct KeepArea<'a> {
    faces: &'a [[u32; 3]],
    ways: &'a [Way],
    to: &'a mut [bool],
}

impl Kernel for KeepArea<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        for (faces, to) in self.faces.chunks(LANES).zip(self.to.chunks_mut(LANES)) {
            let (at, by, more) = gather::<3>(self.ways, faces.iter().copied());
            let end: [Triple<Many>; 3] = [0, 1, 2].map(|c| add(&at[c], &by[c]));
            let mut least = [f32::INFINITY; LANES];
            for which in 0..8usize {
                let p = |c: usize| if (which >> c) & 1 == 1 { end[c] } else { at[c] };
                let n = cross(less(p(1), p(0)), less(p(2), p(0)));
                let square = dot(&n, &n);
                for l in 0..LANES {
                    least[l] = if square.0[l] < least[l] {
                        square.0[l]
                    } else {
                        least[l]
                    };
                }
            }
            // (of a corner that may be turned aside nothing is known; with room for the rounding of single precision)
            let aside = more[0].add(more[1]).add(more[2]);
            for (l, to) in to.iter_mut().enumerate() {
                *to = least[l] > (4.0 * TINY * TINY) as f32 && aside.0[l] == 0.0;
            }
        }
    }
}

#[inline(always)]
fn add(a: &Triple<Many>, b: &Triple<Many>) -> Triple<Many> {
    [a[0].add(b[0]), a[1].add(b[1]), a[2].add(b[2])]
}

impl Kernel for NotApart<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        for pairs in self.pairs.chunks(LANES) {
            let corners = pairs.iter().map(|[f, g]| {
                let (f, g) = (&self.faces[*f as usize], &self.faces[*g as usize]);
                [f[0], f[1], f[2], g[0], g[1], g[2]]
            });
            let (mut at, by, more) = gather::<6>(self.ways, corners);
            let origin = at[0];
            for p in &mut at {
                *p = less(*p, origin);
            }
            let mut open = [true; LANES];
            let sides = |c: usize| {
                let e = [
                    less(at[c + 1], at[c]),
                    less(at[c + 2], at[c + 1]),
                    less(at[c], at[c + 2]),
                ];
                (e, cross(e[0], e[1]))
            };
            let ((ea, na), (eb, nb)) = (sides(0), sides(3));
            let directions = [
                na,
                nb,
                cross(ea[0], na),
                cross(ea[1], na),
                cross(ea[2], na),
                cross(eb[0], nb),
                cross(eb[1], nb),
                cross(eb[2], nb),
            ];
            for n in &directions {
                let long = dot(n, n).sqrt();
                let mut low = [[f32::INFINITY; LANES]; 2];
                let mut high = [[f32::NEG_INFINITY; LANES]; 2];
                for c in 0..6 {
                    let (p, o) = (dot(n, &at[c]).0, dot(n, &by[c]).0);
                    let r = more[c].mul(long).0;
                    let (low, high) = (&mut low[c / 3], &mut high[c / 3]);
                    for l in 0..LANES {
                        let a = p[l] + if o[l] < 0.0 { o[l] } else { 0.0 } - r[l];
                        let b = p[l] + if o[l] > 0.0 { o[l] } else { 0.0 } + r[l];
                        low[l] = if a < low[l] { a } else { low[l] };
                        high[l] = if b > high[l] { b } else { high[l] };
                    }
                }
                for l in 0..LANES {
                    let room = VERGE * long.0[l];
                    // (a direction that is none separates nothing)
                    let apart = (low[1][l] - high[0][l] > room) | (low[0][l] - high[1][l] > room);
                    open[l] &= !apart;
                }
            }
            for (l, p) in pairs.iter().enumerate() {
                if open[l] || self.tiny[p[0] as usize] || self.tiny[p[1] as usize] {
                    self.to.push(*p);
                }
            }
        }
    }
}

/// The vertices' places while they move, seen by every thread. The fourth number says what a vertex of no part still waits for: its turn; its
/// turn beside [`SURE`] where it is known beforehand that it makes its whole step then (its place here is then still the one it leaves); the
/// last number of all for one that has had its turn, and for every other vertex.
struct Places(Vec<[AtomicU32; 4]>);

impl Places {
    /// Whether no vertex of `face` still waits for a turn before `now`.
    #[inline(always)]
    fn is_ready(&self, face: &[u32; 3], now: u32) -> bool {
        (face.iter()).all(|&v| self.0[v as usize][3].load(Acquire) >= now)
    }

    /// A vertex has had its turn.
    #[inline(always)]
    fn done(&self, v: u32) {
        self.0[v as usize][3].store(NEVER, Release);
    }

    #[inline(always)]
    fn get(&self, v: u32) -> [f32; 3] {
        let p = &self.0[v as usize];
        [0, 1, 2].map(|k| f32::from_bits(p[k].load(Relaxed)))
    }

    fn set(&self, v: u32, p: [f32; 3]) {
        for (to, c) in self.0[v as usize].iter().zip(p) {
            to.store(c.to_bits(), Relaxed);
        }
    }
}

/// Marks the turn of a vertex that makes its step whatever the others do.
const SURE: u32 = 1 << 31;

/// Everything a turn looks at.
struct Turn<'a> {
    near: &'a Layout,
    places: &'a Places,
    step: &'a [Four],
    ahead: &'a Ahead,
    close: &'a Closeby,
    /// The faces that may leave their boxes there.
    strays: &'a [u32],
    tries: &'a Tries,
    /// The faces of nearly no area at the step's start: all that share a voxel with them are ahead of them.
    tiny: &'a [bool],
    /// The faces that cannot lose their area in this step.
    kept: &'a [bool],
    /// The vertices with a neighbour that may come too near.
    tight: &'a [bool],
    /// The vertices none of whose faces has anything ahead or can lose its area.
    open: &'a [bool],
    /// Longer than any side of a face in this step, mm.
    reach: f32,
    /// Each face's box for the whole step.
    boxes: &'a [Bounds],
    parts: &'a plain::Parts,
    /// The first turn of a vertex of no part.
    border: u32,
    /// A vertex was turned away from its part: the step is made again in the plain way.
    is_away: &'a AtomicBool,
}

/// The faces that lost their area in this step, each with the whole voxels it can come into.
#[derive(Default)]
struct Shrunk {
    faces: Vec<(u32, Bounds)>,
    /// The blocks of space from where a vertex has a face that may come into one of them, a bit each.
    blocks: Vec<u64>,
}

/// Blocks of 4 mm, 128 to an axis, the origin in the middle; what is further out counts to the last.
fn block(c: f32) -> usize {
    (c * 0.25 + 64.0).clamp(0.0, 127.0) as usize
}

/// What a turn asks about the faces that lost their area earlier in this step.
trait Lost {
    /// Whether none of them may come near the faces of vertex `v`, at `p`.
    fn is_alone(&self, turn: &Turn, v: u32, p: &[f32; 3]) -> bool;
    /// Whether one of them that may meet face `f`, in the box `b` now, is what `test` looks for.
    fn any(&self, f: usize, b: &Bounds, test: impl Fn(u32) -> bool) -> bool;
    /// Face `f` has lost its area.
    fn lose(&mut self, turn: &Turn, f: u32);
}

impl Lost for Shrunk {
    #[inline(always)]
    fn is_alone(&self, turn: &Turn, v: u32, p: &[f32; 3]) -> bool {
        !self.may_reach(p) || {
            let star = turn.near.star(v).iter();
            let all = star.fold(Bounds::NONE, |b, c| b.and(&turn.boxes[c.face()]));
            self.meet(&all).next().is_none()
        }
    }

    fn any(&self, _: usize, b: &Bounds, test: impl Fn(u32) -> bool) -> bool {
        self.meet(b).any(test)
    }

    fn lose(&mut self, turn: &Turn, f: u32) {
        if !self.faces.iter().any(|(g, _)| *g == f) {
            let face = &turn.near.faces()[f as usize];
            let b = turn.tries.whole_voxels(face, turn.boxes[f as usize]);
            self.add(f, b, turn.reach);
        }
    }
}

/// The faces with a corner of no part that may lose their area in this step, and which others are near enough to be asked about them then:
/// so a vertex knows whom it has to do with.
#[derive(Default)]
struct Frail {
    /// The faces, their voxels, and whether each has lost its area.
    faces: Vec<(u32, Bounds)>,
    lost: Vec<AtomicBool>,
    /// The faces near each, itself among them.
    near: Vec<Vec<u32>>,
    /// For each face of the surface the numbers of those it is near.
    first: Vec<u32>,
    of: Vec<u32>,
}

impl Frail {
    fn new(turn: &Turn, threads: usize, is_one: impl Fn(usize, &[u32; 3]) -> bool) -> Frail {
        let faces = turn.near.faces();
        let list: Vec<(u32, Bounds)> = (faces.iter().enumerate())
            .filter(|(f, face)| is_one(*f, face))
            .map(|(f, face)| (f as u32, turn.tries.whole_voxels(face, turn.boxes[f])))
            .collect();
        let mut near: Vec<Vec<u32>> = vec![Vec::new(); list.len()];
        each(threads, pieces(&mut near, 32), |(first, near)| {
            for (i, near) in near.iter_mut().enumerate() {
                turn.around(&list[first + i].1, |g| near.push(g));
            }
        });
        let mut first = vec![0u32; faces.len() + 2];
        for &g in near.iter().flatten() {
            first[g as usize + 2] += 1;
        }
        for i in 2..first.len() {
            first[i] += first[i - 1];
        }
        let mut of = vec![0; first[first.len() - 1] as usize];
        for (i, near) in near.iter().enumerate() {
            for &g in near {
                let to = &mut first[g as usize + 1];
                of[*to as usize] = i as u32;
                *to += 1;
            }
        }
        first.pop();
        Frail {
            lost: list.iter().map(|_| AtomicBool::new(false)).collect(),
            faces: list,
            near,
            first,
            of,
        }
    }

    /// The numbers of those face `f` is near.
    #[inline(always)]
    fn of(&self, f: usize) -> &[u32] {
        &self.of[self.first[f] as usize..self.first[f + 1] as usize]
    }

    #[inline(always)]
    fn is_lost(&self, i: u32) -> bool {
        self.lost[i as usize].load(Relaxed)
    }
}

/// The faces that lost their area, as a vertex of no part sees them: those of the parts, all known by then, and those of the vertices
/// before it.
struct Known<'a> {
    parts: &'a Shrunk,
    frail: &'a Frail,
}

impl Lost for Known<'_> {
    #[inline(always)]
    fn is_alone(&self, turn: &Turn, v: u32, p: &[f32; 3]) -> bool {
        let frail = self.frail;
        self.parts.is_alone(turn, v, p)
            && !(turn.near.star(v).iter())
                .any(|c| frail.of(c.face()).iter().any(|&i| frail.is_lost(i)))
    }

    fn any(&self, f: usize, b: &Bounds, test: impl Fn(u32) -> bool) -> bool {
        self.parts.any(f, b, &test)
            || self.frail.of(f).iter().any(|&i| {
                let (g, c) = &self.frail.faces[i as usize];
                self.frail.is_lost(i) && c.meets(b) && test(*g)
            })
    }

    fn lose(&mut self, _: &Turn, f: u32) {
        if let Ok(i) = self.frail.faces.binary_search_by_key(&f, |(f, _)| *f) {
            self.frail.lost[i].store(true, Relaxed);
        }
    }
}

impl Shrunk {
    /// One more; `reach`: no side of a face is longer in this step.
    fn add(&mut self, f: u32, b: Bounds, reach: f32) {
        self.blocks.resize(128 * 128 * 2, 0);
        self.faces.push((f, b));
        let b = b.grown(reach);
        for x in block(b.low[0])..=block(b.high[0]) {
            for y in block(b.low[1])..=block(b.high[1]) {
                for z in block(b.low[2])..=block(b.high[2]) {
                    self.blocks[(x * 128 + y) * 2 + z / 64] |= 1 << (z % 64);
                }
            }
        }
    }

    /// Whether a vertex may have a face that comes into one's voxels.
    #[inline(always)]
    fn may_reach(&self, p: &[f32; 3]) -> bool {
        if self.faces.is_empty() {
            return false;
        }
        let [x, y, z] = p.map(block);
        self.blocks[(x * 128 + y) * 2 + z / 64] >> (z % 64) & 1 != 0
    }

    fn meet<'a>(&'a self, b: &'a Bounds) -> impl Iterator<Item = u32> + 'a {
        let near = self.faces.iter().filter(move |(_, c)| c.meets(b));
        near.map(|(f, _)| *f)
    }
}

/// What a turn did: the step made, and whether a face was in the way.
type Made = ([f32; 3], bool);

/// Up to sixteen pairs of faces with their corners beside each other's: a vertex's own face as the ways from the vertex to its two other
/// corners, the other face's three corners seen from the vertex too.
struct Pairs {
    own: [Triple<[f32; LANES]>; 2],
    other: [Triple<[f32; LANES]>; 3],
}

/// Which pairs a plane keeps apart: that of one of the two, with the other wholly on one side of it by more than [`CLEAR`]. FreeSurfer's
/// test looks at these two planes first and says "no" to such a pair, so nothing else needs to be asked.
/// Where neither does, the six directions along the planes across the triangles' sides are asked, with the room of [`VERGE`]: the faces of
/// two banks of a fold that touch lie nearly in one plane, most of them beside each other.
struct ApartNow<'a> {
    pairs: &'a Pairs,
    count: usize,
}

/// A distance from a plane that no rounding makes 0, mm.
const CLEAR: f32 = 1e-3;

impl Kernel for ApartNow<'_> {
    type Out = u32;
    #[inline(always)]
    fn run<const BYTES: usize>(self) -> u32 {
        let many = |t: &Triple<[f32; LANES]>| [Many(t[0]), Many(t[1]), Many(t[2])];
        let [a, b] = self.pairs.own.each_ref().map(many);
        let [u, v, w] = self.pairs.other.each_ref().map(many);
        let n = cross(a, b);
        let m = cross(less(v, u), less(w, u));
        let (long_n, long_m) = (dot(&n, &n), dot(&m, &m));
        let on_n = [dot(&n, &u), dot(&n, &v), dot(&n, &w)];
        let from = dot(&m, &u);
        let on_m = [from, from.sub(dot(&m, &a)), from.sub(dot(&m, &b))];
        const LEAST: f32 = (4.0 * TINY * TINY) as f32;
        let mut apart = [0u8; LANES];
        for l in 0..LANES {
            let beside = |d: &[Many; 3], long: f32| {
                let (x, y, z) = (d[0].0[l], d[1].0[l], d[2].0[l]);
                let low = if x < y { x } else { y };
                let low = if z < low { z } else { low };
                let high = if x > y { x } else { y };
                let high = if z > high { z } else { high };
                let clear = CLEAR * CLEAR * long;
                ((low > 0.0) & (low * low > clear)) | ((high < 0.0) & (high * high > clear))
            };
            // (a face of nearly no area has no plane, and is in the plane of everything: FreeSurfer's own test decides)
            let planes = (long_n.0[l] > LEAST) & (long_m.0[l] > LEAST);
            let one = beside(&on_n, long_n.0[l]) | beside(&on_m, long_m.0[l]);
            apart[l] = u8::from(planes & one);
        }
        let mut bits = 0;
        for (l, a) in apart.iter().enumerate() {
            bits |= u32::from(*a) << l;
        }
        let all = u32::MAX >> (32 - self.count);
        if bits & all == all {
            return bits;
        }
        // (the vertex itself is the origin: the own face's first corner)
        let across = [
            cross(a, n),
            cross(b, n),
            cross(less(b, a), n),
            cross(less(v, u), m),
            cross(less(w, u), m),
            cross(less(w, v), m),
        ];
        let mut beside = [0u8; LANES];
        for d in &across {
            let long = dot(d, d);
            let own = [dot(d, &a), dot(d, &b)];
            let other = [dot(d, &u), dot(d, &v), dot(d, &w)];
            for l in 0..LANES {
                let least = |x: f32, y: f32| if x < y { x } else { y };
                let most = |x: f32, y: f32| if x > y { x } else { y };
                let (p, q) = (own[0].0[l], own[1].0[l]);
                let (x, y, z) = (other[0].0[l], other[1].0[l], other[2].0[l]);
                let one = least(least(x, y), z) - most(most(p, q), 0.0);
                let two = least(least(p, q), 0.0) - most(most(x, y), z);
                let gap = most(one, two);
                let planes = (long_n.0[l] > LEAST) & (long_m.0[l] > LEAST);
                beside[l] |=
                    u8::from(planes & (gap > 0.0) & (gap * gap > VERGE * VERGE * long.0[l]));
            }
        }
        for (l, a) in beside.iter().enumerate() {
            bits |= u32::from(*a) << l;
        }
        bits
    }
}

impl Turn<'_> {
    /// Where a vertex is when turn `now` comes.
    #[inline(always)]
    fn at(&self, v: u32, now: u32) -> [f32; 3] {
        let p = self.places.get(v);
        let turn = self.places.0[v as usize][3].load(Relaxed);
        if turn & SURE != 0 && turn != NEVER && turn & !SURE < now {
            return self.end(v, p);
        }
        p
    }

    /// Where a whole step ends that begins at `p`.
    #[inline(always)]
    fn end(&self, v: u32, p: [f32; 3]) -> [f32; 3] {
        let d = &self.step[v as usize];
        [p[0] + d[0], p[1] + d[1], p[2] + d[2]]
    }

    /// Moves vertex `v`; `shrunk`: the faces that lost their area in this step.
    fn take(&self, v: u32, shrunk: &mut impl Lost) -> Made {
        let p = self.places.get(v);
        let now = self.tries.turn[v as usize];
        let o = &self.step[v as usize];
        let mut d = [o[0], o[1], o[2]];
        let star = self.near.star(v);
        let alone = shrunk.is_alone(self, v, &p);
        if self.open[v as usize] && alone {
            self.places.set(v, self.end(v, p));
            return (d, false);
        }
        let faces = self.near.faces();
        if self.tight[v as usize] {
            for &w in self.near.around(v as usize) {
                let q = self.at(w, now);
                let e = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
                let far = ((e[0] * e[0] + e[1] * e[1]) + e[2] * e[2]).sqrt();
                if far <= self.tries.touching {
                    let e = if far > 0.0 { e.map(|c| c / far) } else { e };
                    let c = (e[0] * d[0] + e[1] * d[1]) + e[2] * d[2];
                    if c > 0.0 {
                        for k in 0..3 {
                            d[k] -= c * e[k];
                        }
                        let end = [p[0] + d[0], p[1] + d[1], p[2] + d[2]];
                        let (from, to) = (self.parts.part(&p), self.parts.part(&end));
                        if self.tries.turn[v as usize] < self.border && from != to {
                            self.is_away.store(true, Relaxed);
                        }
                    }
                }
            }
        }
        let q = [p[0] + d[0], p[1] + d[1], p[2] + d[2]];
        let moved = |f: usize, to: [f32; 3]| {
            faces[f].map(|w| if w == v { to } else { self.at(w, now) }.map(f64::from))
        };
        let unseen = Cell::new(false);
        let blocked = self.meets_ahead(v, q, &|w| self.at(w, now), &unseen)
            || star.iter().any(|c| {
                let f = c.face();
                (!alone || (!self.tiny[f] && !self.kept[f]))
                    && self.meets(f, &moved(f, q), v, (!alone).then_some(&*shrunk), &unseen)
            });
        if unseen.get() {
            self.tries.unseen.store(true, Relaxed);
        }
        if blocked {
            return ([0.0; 3], true);
        }
        self.places.set(v, q);
        for c in star {
            let f = c.face();
            if !self.kept[f] && !self.tiny[f] && is_tiny(&moved(f, q)) {
                shrunk.lose(self, f as u32);
            }
        }
        (d, false)
    }

    /// Whether a face of vertex `v`, moved to `q`, meets one of those that could be in its way, the other vertices where `at` says.
    #[inline(always)]
    fn meets_ahead(
        &self,
        v: u32,
        q: [f32; 3],
        at: &impl Fn(u32) -> [f32; 3],
        unseen: &Cell<bool>,
    ) -> bool {
        let faces = self.near.faces();
        let mut pairs = Pairs {
            own: [[[0.0; LANES]; 3]; 2],
            other: [[[0.0; LANES]; 3]; 3],
        };
        let mut who = [[0u32; 2]; LANES];
        let mut n = 0;
        let look = |pairs: &Pairs, who: &[Pair]| {
            let apart = wide::run(ApartNow {
                pairs,
                count: who.len(),
            });
            who.iter().enumerate().any(|(l, &[f, g])| {
                if apart >> l & 1 == 1 {
                    return false;
                }
                let place = |w: u32| if w == v { q } else { at(w) }.map(f64::from);
                let t = faces[f as usize].map(place);
                let other = &faces[g as usize];
                let u = other.map(place);
                triangle_meets(&t, &Plane::of(&t), &u)
                    && self.tries.share_a_voxel(&t, other, &u, v, unseen)
            })
        };
        for c in self.near.star(v) {
            let (f, k) = (c.face(), c.place());
            let ahead = self.ahead.of(f);
            if ahead.is_empty() {
                continue;
            }
            let own = [1, 2].map(|i| {
                let p = at(faces[f][(k + i) % 3]);
                [p[0] - q[0], p[1] - q[1], p[2] - q[2]]
            });
            for &g in ahead {
                for (to, own) in pairs.own.iter_mut().zip(&own) {
                    for k in 0..3 {
                        to[k][n] = own[k];
                    }
                }
                for (to, &w) in pairs.other.iter_mut().zip(&faces[g as usize]) {
                    let p = at(w);
                    for k in 0..3 {
                        to[k][n] = p[k] - q[k];
                    }
                }
                who[n] = [f as u32, g];
                n += 1;
                if n == LANES {
                    if look(&pairs, &who) {
                        return true;
                    }
                    n = 0;
                }
            }
        }
        n > 0 && look(&pairs, &who[..n])
    }

    /// Whether face `f`, with vertex `v` moved at `t`, meets one that was not known to be in its way before the step: one that has lost its
    /// area, or any where it has lost its own.
    fn meets(
        &self,
        f: usize,
        t: &Triangle,
        v: u32,
        shrunk: Option<&impl Lost>,
        unseen: &Cell<bool>,
    ) -> bool {
        let faces = self.near.faces();
        let now = self.tries.turn[v as usize];
        let plane = Plane::of(t);
        let test = |g: u32| {
            let other = &faces[g as usize];
            let u = other.map(|w| self.at(w, now).map(f64::from));
            triangle_meets(t, &plane, &u) && self.tries.share_a_voxel(t, other, &u, v, unseen)
        };
        let ahead = self.ahead.of(f);
        let new = |g: u32| {
            !ahead.contains(&g)
                && !self.near.out[g as usize]
                && !share_a_corner(&faces[f], &faces[g as usize])
        };
        if let Some(shrunk) = shrunk
            && shrunk.any(f, &around(t), |g| new(g) && test(g))
        {
            return true;
        }
        if self.tiny[f] || !is_tiny(t) {
            return false;
        }
        let mut found = false;
        let all = whole_voxels_as_wide(around(t), self.tries.rule.voxel);
        self.around(&all, |g| {
            found = found || (new(g) && test(g));
        });
        found
    }

    /// The faces that may come into a box in this step.
    fn around(&self, b: &Bounds, mut each: impl FnMut(u32)) {
        self.close.around(b, &mut each);
        for &f in self.strays {
            if self.boxes[f as usize].meets(b) {
                each(f);
            }
        }
    }

    /// Whether a vertex that moves lies in no part.
    fn is_border(&self, v: u32) -> bool {
        let t = self.tries.turn[v as usize];
        t != NEVER && t >= self.border
    }

    /// Whether a vertex of no part makes its whole step whatever the others do: nothing is ahead of its faces, and none that loses its area
    /// can come near them.
    fn is_sure(&self, v: u32, parts: &Shrunk, frail: &Frail) -> bool {
        self.open[v as usize]
            && (self.near.star(v).iter()).all(|c| frail.of(c.face()).is_empty())
            && parts.is_alone(self, v, &self.places.get(v))
    }

    /// Whether every vertex whose turn comes before that of `v`, and that looks at `v` or is looked at by it, has had it. (Who looks at whom
    /// is the same both ways: the corners of faces ahead of each other, of a face that may lose its area and of those near it.)
    #[inline(always)]
    fn is_next(&self, v: u32, frail: &Frail) -> bool {
        let now = self.tries.turn[v as usize];
        let faces = self.near.faces();
        let ready = |g: u32| self.places.is_ready(&faces[g as usize], now);
        self.near.star(v).iter().all(|c| {
            let f = c.face();
            ready(f as u32)
                && self.ahead.of(f).iter().all(|&g| ready(g))
                && frail.of(f).iter().all(|&i| {
                    let own = frail.faces[i as usize].0;
                    ready(own)
                        && (own != f as u32 || frail.near[i as usize].iter().all(|&g| ready(g)))
                })
        })
    }
}

/// The vertices of no part in one piece of the surface, by their turns, and what those that had one did.
struct Region {
    list: Vec<u32>,
    made: Vec<Made>,
}

/// The two axes along which the turns of some vertices tell least of where they lie. (The numbers of recon-all's surfaces run from the back
/// of the head to its front.)
fn across(at: &[Four], list: &[u32]) -> [usize; 2] {
    let n = list.len().max(1) as f64;
    let mut told = [0, 1, 2].map(|k| {
        let (mut sum, mut squares, mut with) = (0f64, 0f64, 0f64);
        for (i, &v) in list.iter().enumerate() {
            let c = f64::from(at[v as usize][k]);
            sum += c;
            squares += c * c;
            with += c * i as f64;
        }
        let spread = (squares - sum * sum / n).max(1e-9).sqrt();
        ((with - sum * (n - 1.0) / 2.0).abs() / spread, k)
    });
    told.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    [told[0].1, told[1].1]
}

/// Cuts some vertices into `count` pieces of one size, by straight cuts across two axes; `piece`: each vertex's.
fn cut(list: &mut [u32], at: &[Four], axes: [usize; 2], first: u8, count: usize, piece: &mut [u8]) {
    if count <= 1 || list.len() <= 1 {
        for &v in list.iter() {
            piece[v as usize] = first;
        }
        return;
    }
    let long = axes.map(|k| {
        let of = list.iter().map(|&v| at[v as usize][k]);
        of.clone().fold(f32::NEG_INFINITY, f32::max) - of.fold(f32::INFINITY, f32::min)
    });
    let k = axes[usize::from(long[1] > long[0])];
    let half = count / 2;
    let middle = list.len() * half / count;
    list.select_nth_unstable_by(middle, |&a, &b| {
        at[a as usize][k].total_cmp(&at[b as usize][k])
    });
    let (low, high) = list.split_at_mut(middle);
    cut(low, at, axes, first, half, piece);
    cut(high, at, axes, first + half as u8, count - half, piece);
}

/// The vertices of no part on several threads, each in its turn as far as anybody can tell: pieces of the surface, each gone through in the
/// order of the turns until a vertex has to do with one of another piece that comes before it. The pieces lie side by side as seen along
/// the way the turns go, so that all of them move on together. The first vertex left never has to wait, so it goes on whichever threads
/// are running.
fn in_turns(
    turn: &Turn,
    parts: &Shrunk,
    frail: &Frail,
    (list, at): (&[u32], &[Four]),
    threads: usize,
) -> Vec<Region> {
    const PIECES: usize = 2;
    let count = (PIECES * threads).min(list.len()).clamp(1, 255);
    let mut piece = vec![0u8; at.len()];
    cut(
        &mut list.to_vec(),
        at,
        across(at, list),
        0,
        count,
        &mut piece,
    );
    let mut lists: Vec<Vec<u32>> = vec![Vec::with_capacity(list.len() / count + 1); count];
    for &v in list {
        lists[usize::from(piece[v as usize])].push(v);
    }
    let regions: Vec<Mutex<Region>> = (lists.into_iter())
        .map(|list| {
            Mutex::new(Region {
                made: Vec::with_capacity(list.len()),
                list,
            })
        })
        .collect();
    let some = |r: &&Mutex<Region>| r.lock().is_ok_and(|r| !r.list.is_empty());
    let left = AtomicU32::new(regions.iter().filter(some).count() as u32);
    let advance = |r: usize| -> bool {
        let Ok(mut region) = regions[r].try_lock() else {
            return false;
        };
        let Region { list, made } = &mut *region;
        let began = made.len();
        if began == list.len() {
            return false;
        }
        let mut known = Known { parts, frail };
        for &v in &list[began..] {
            if !turn.is_next(v, frail) {
                break;
            }
            made.push(turn.take(v, &mut known));
            turn.places.done(v);
        }
        if made.len() == list.len() {
            left.fetch_sub(1, Release);
        }
        made.len() > began
    };
    each(threads, (0..threads).collect(), |t| {
        let own = count * t / threads..count * (t + 1) / threads;
        let mut idle = 0u32;
        while left.load(Acquire) > 0 {
            let mut moved = own.clone().fold(false, |m, r| advance(r) | m);
            if !moved && idle > 32 {
                // (its own are done, or wait for a piece whose thread may not be running)
                moved = (0..count).any(advance);
            }
            if moved {
                idle = 0;
                continue;
            }
            idle += 1;
            if idle.is_multiple_of(64) {
                std::thread::yield_now();
            } else {
                std::hint::spin_loop();
            }
        }
    });
    (regions.into_iter())
        .map(|r| r.into_inner().unwrap_or_else(PoisonError::into_inner))
        .collect()
}

/// Moves every vertex that may by `dt` times its pull, which becomes the step it made; `refused`: those a face held back.
pub(crate) fn step(
    s: &mut Shape,
    tries: &mut Tries,
    pull: &mut [Four],
    refused: &mut [bool],
    dt: f32,
) {
    let threads = s.threads;
    let near = &tries.layout;
    let at = near.arranged(&s.at, threads);
    let step = steps(
        &near.arranged(pull, threads),
        dt,
        tries.rule.longest,
        threads,
    );
    let ways = filled(threads, step.len(), |v| way(&at[v], &step[v]));
    let (parts, lists) = order(near, &ways, tries.touching, threads);
    let is_away = AtomicBool::new(false);
    let first_border = lists[..lists.len() - 1].iter().map(Vec::len).sum::<usize>() as u32;
    // (a still vertex's step counts for the order alone)
    let step = filled(threads, step.len(), |v| {
        if near.still[v] { [0.0; 4] } else { step[v] }
    });
    // T:mv-order
    let turns: Vec<AtomicU32> = (0..step.len()).map(|_| AtomicU32::new(NEVER)).collect();
    let mut first = 0;
    let jobs = lists.iter().map(|list| {
        first += list.len();
        (first - list.len(), list)
    });
    each(
        threads,
        jobs.collect(),
        |(first, list): (usize, &Vec<u32>)| {
            for (i, &v) in list.iter().enumerate() {
                turns[v as usize].store((first + i) as u32, Relaxed);
            }
        },
    );
    let turns = turns.into_iter().map(AtomicU32::into_inner).collect();
    tries.turn = turns;
    let near = &tries.layout;
    let faces = near.faces();
    // a step turned aside by a vertex too near ends elsewhere, no further away
    let tight = tight(near, &at, &step, tries.touching, threads);
    let ways = filled(threads, step.len(), |v| {
        if tight[v] {
            let p = [at[v][0], at[v][1], at[v][2]];
            Bounds { low: p, high: p }.grown(step[v][3] + 1e-3)
        } else if near.still[v] {
            way(&at[v], &step[v])
        } else {
            ways[v]
        }
    });
    // T:mv-tight
    let paths: Vec<Way> = filled(threads, step.len(), |v| {
        let o = &step[v];
        let o = if tight[v] {
            [0.0, 0.0, 0.0, o[3] + 1e-3]
        } else {
            [o[0], o[1], o[2], 0.0]
        };
        [at[v], o]
    });
    let mut kept = vec![false; faces.len()];
    each(threads, pieces(&mut kept, 8192), |(first, to)| {
        wide::run(KeepArea {
            faces: &faces[first..][..to.len()],
            ways: &paths,
            to,
        });
    });
    let mut tiny = vec![false; faces.len()];
    let mut boxes = vec![Bounds::NONE; faces.len()];
    let jobs = pieces(&mut tiny, 8192)
        .into_iter()
        .zip(pieces(&mut boxes, 8192));
    each(threads, jobs.collect(), |((first, tiny), (_, boxes))| {
        for (i, (tiny, to)) in tiny.iter_mut().zip(boxes).enumerate() {
            let f = &faces[first + i];
            let [a, b, c] = f.map(|v| &ways[v as usize]);
            let b = a.and(b).and(c);
            *tiny = !kept[first + i] && is_tiny(&corners(&at, f));
            *to = if *tiny {
                tries.whole_voxels(f, b)
            } else {
                b.grown(VERGE / 2.0)
            };
        }
    });
    // T:mv-boxes
    let keep = |pairs: &[Pair], to: &mut Vec<Pair>| {
        wide::run(NotApart {
            pairs,
            faces,
            ways: &paths,
            tiny: &tiny,
            to,
        });
    };
    // the pairs near each other, those of a step before while they serve
    let mut nearby = tries.nearby.take();
    let mut strays = nearby.as_ref().and_then(|n| n.strays(&paths, threads));
    if strays.is_none() && tries.rule.short {
        // (how far the vertices go in a step, but for the few that go furthest)
        let mut far = filled(threads, paths.len(), |v| paths[v][1][3].max(step[v][3]));
        let most = far.len().saturating_sub(1 + STRAYS / 2);
        let longest = *far.select_nth_unstable_by(most, f32::total_cmp).1;
        let room = (AHEAD.0 * longest).max(0.01);
        nearby = (room <= AHEAD.1).then(|| Nearby::new(&at, faces, room, threads));
        strays = nearby.as_ref().and_then(|n| n.strays(&paths, threads));
    }
    let nearby = nearby.filter(|_| strays.is_some());
    let fresh = nearby
        .is_none()
        .then(|| Closeby::new(&boxes, faces, threads));
    let close = match (&nearby, &fresh) {
        (Some(n), _) => &n.close,
        (_, Some(c)) => c,
        _ => unreachable!("one of the two is made"),
    };
    // T:mv-close
    let of_strays = strays.iter().flatten().flat_map(|&v| near.star(v));
    let mut strays: Vec<u32> = of_strays.map(|c| c.face() as u32).collect();
    let pairs = if let Some(n) = &nearby {
        let mut special = strays.clone();
        special.extend((0..faces.len() as u32).filter(|&f| tiny[f as usize]));
        special.sort_unstable();
        special.dedup();
        n.pairs(&special, &boxes, faces, tries.rule.voxel, threads, &keep)
    } else {
        strays.clear();
        close.pairs(faces, threads, keep)
    };
    // T:mv-pairs
    let ahead = Ahead::new(&near.out, &pairs);
    let open = filled(threads, tight.len(), |v| {
        let free = |c: &Corner| kept[c.face()] && ahead.of(c.face()).is_empty();
        !tight[v] && near.star(v as u32).iter().all(free)
    });
    // T:mv-ahead
    drop(pairs);
    let places = Places(
        (at.iter().zip(&tries.turn))
            .map(|(p, &turn)| {
                let waits = if turn >= first_border { turn } else { NEVER };
                [p[0].to_bits(), p[1].to_bits(), p[2].to_bits(), waits].map(AtomicU32::new)
            })
            .collect(),
    );
    let longest = boxes.iter().fold(0f32, |l, b| {
        let side = |k: usize| b.high[k] - b.low[k];
        l.max(side(0)).max(side(1)).max(side(2))
    });
    let reach = longest + 1.0;
    let turn = Turn {
        near,
        places: &places,
        step: &step,
        ahead: &ahead,
        close,
        strays: &strays,
        tries,
        tiny: &tiny,
        kept: &kept,
        tight: &tight,
        open: &open,
        reach,
        boxes: &boxes,
        parts: &parts,
        border: first_border,
        is_away: &is_away,
    };
    let mut made: Vec<(Vec<Made>, Shrunk)> = lists.iter().map(|_| Default::default()).collect();
    let (cells, border) = lists.split_at(PARTS * PARTS * PARTS);
    let (made_parts, made_border) = made.split_at_mut(cells.len());
    each(
        threads,
        cells.iter().zip(made_parts.iter_mut()).collect(),
        |(list, (made, shrunk))| {
            made.reserve(list.len());
            for &v in list {
                made.push(turn.take(v, shrunk));
            }
        },
    );
    // T:mv-parts
    let (made_last, all) = &mut made_border[0];
    for (_, shrunk) in made_parts.iter() {
        for &(f, b) in &shrunk.faces {
            all.add(f, b, reach);
        }
    }
    let mut regions = Vec::new();
    if threads <= 1 {
        made_last.reserve(border[0].len());
        for &v in &border[0] {
            made_last.push(turn.take(v, all));
        }
    } else {
        let frail = Frail::new(&turn, threads, |f, face| {
            !kept[f] && !tiny[f] && face.iter().any(|&v| turn.is_border(v))
        });
        // T:mv-frail
        // most of them make their whole step whatever the others do: who looks at one of those knows where it is at any turn
        let is_sure = filled(threads, step.len(), |v| {
            turn.is_border(v as u32) && turn.is_sure(v as u32, all, &frail)
        });
        let (sure, open): (Vec<u32>, Vec<u32>) =
            border[0].iter().partition(|&&v| is_sure[v as usize]);
        for &v in &sure {
            places.0[v as usize][3].store(tries.turn[v as usize] | SURE, Relaxed);
        }
        regions = in_turns(&turn, all, &frail, (&open, &at), threads);
        let whole = |&v: &u32| {
            let d = &step[v as usize];
            places.set(v, turn.end(v, places.get(v)));
            ([d[0], d[1], d[2]], false)
        };
        regions.push(Region {
            made: sure.iter().map(whole).collect(),
            list: sure,
        });
    }
    tries.nearby = nearby;
    // T:mv-turns
    if is_away.into_inner() {
        tries.away = true;
        let of = |near: &Layout, t: &Try| Try {
            turn: near.restored(&t.turn),
            end: near.restored(&t.end),
        };
        let done: Vec<Try> = tries.done.iter().map(|t| of(near, t)).collect();
        let mut listing = plain::Listing::new(tries.rule.voxel.into());
        listing.after(s, &tries.from, &done);
        let how = (dt, tries.touching, tries.lost);
        let longest = tries.rule.longest;
        let turn = plain::step(s, &mut listing, pull, refused, longest, how);
        tries.turn = tries.layout.arranged(&turn, threads);
        let at = s.at.clone();
        s.place(at);
        return;
    }
    let parts = lists
        .iter()
        .zip(&made)
        .map(|(list, (made, _))| (list, made));
    for (list, made) in parts.chain(regions.iter().map(|r| (&r.list, &r.made))) {
        for (&v, (d, blocked)) in list.iter().zip(made) {
            let v = near.old_of[v as usize] as usize;
            pull[v] = [d[0], d[1], d[2], 0.0];
            refused[v] = *blocked;
        }
    }
    let moved = filled(threads, s.at.len(), |v| {
        let q = places.get(near.new_of[v]);
        [q[0], q[1], q[2], s.at[v][3]]
    });
    s.place(moved);
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use larmorx_fs_surf::Mesh;

    use super::*;

    /// A ball of `n` rings of `n` vertices and two poles, some 0.7 mm from one to the next, crumpled by `noise` mm.
    fn ball(n: u32, noise: f32, draw: &mut impl FnMut() -> f32) -> Shape {
        let (rings, around) = (n, n);
        let at = |r: u32, a: u32| 1 + r * around + a % around;
        let mut faces = Vec::new();
        for a in 0..around {
            faces.push([0, at(0, a), at(0, a + 1)]);
            faces.push([1 + rings * around, at(rings - 1, a + 1), at(rings - 1, a)]);
            for r in 0..rings - 1 {
                faces.push([at(r, a), at(r + 1, a), at(r + 1, a + 1)]);
                faces.push([at(r, a), at(r + 1, a + 1), at(r, a + 1)]);
            }
        }
        let radius = n as f32 * 0.7 / 6.0;
        // (a point on a circle by a rational formula: no function that differs between machines)
        let circle = |t: f32| {
            let quarter = (t * 4.0).floor();
            let u = t * 4.0 - quarter;
            let d = 1.0 + u * u;
            let (c, s) = ((1.0 - u * u) / d, 2.0 * u / d);
            match quarter as i32 % 4 {
                0 => (c, s),
                1 => (-s, c),
                2 => (-c, -s),
                _ => (s, -c),
            }
        };
        let mut places = vec![[0.0, 0.0, radius, 0.0]];
        for r in 0..rings {
            let (z, wide) = circle((r + 1) as f32 / (2 * (rings + 1)) as f32);
            for a in 0..around {
                let (x, y) = circle(a as f32 / around as f32);
                places.push([x * wide * radius, y * wide * radius, z * radius, 0.0]);
            }
        }
        places.push([0.0, 0.0, -radius, 0.0]);
        for p in &mut places {
            for c in &mut p[..3] {
                *c += noise * (draw() - 0.5);
            }
        }
        Shape::new(Arc::new(Mesh::new(places.len(), faces)), places, 1)
    }

    /// Three tries of a step on crumpled balls, beside the plain way, on one thread and on three.
    #[test]
    fn beside_the_plain_step() {
        let mut state = 11u32;
        let mut draw = || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 8) as f32 / (1 << 24) as f32
        };
        let (mut blocked, mut moved) = (0, 0);
        for case in 0..24 {
            let n = [9, 14, 40][case % 3];
            let noise = [0.1, 0.5, 1.2, 0.0][case % 4];
            // (the placement's step, and one of an expansion)
            let rule = [
                Rule::default(),
                Rule {
                    longest: 0.1,
                    voxel: 0.7371,
                    short: true,
                },
            ][case / 4 % 2];
            let mut start = ball(n, noise, &mut draw);
            for v in 0..start.vertices() {
                if draw() < 0.05 {
                    start.rip(v);
                }
                // (some so near each other that their faces have no area)
                if v > 9 && draw() < 0.01 {
                    let p = start.at[v - 1];
                    start.at[v] = [p[0] + 0.004 * draw(), p[1], p[2], 0.0];
                }
            }
            let pull: Vec<Four> = (0..start.vertices())
                .map(|_| {
                    let d = [0; 3].map(|_| 2.0 * (draw() - 0.5));
                    [d[0], d[1], d[2], 0.0]
                })
                .collect();
            let mut want = start.clone();
            let (mut pulled, mut refused) = (pull.clone(), vec![false; pull.len()]);
            let mut listing = plain::Listing::new(rule.voxel.into());
            listing.fill(&want);
            let mut steps = Vec::new();
            for dt in [0.5, 0.25, 0.125] {
                want.place(start.at.clone());
                plain::step(
                    &mut want,
                    &mut listing,
                    &mut pulled,
                    &mut refused,
                    rule.longest,
                    (dt, 0.01, false),
                );
                steps.push((want.at.clone(), pulled.clone(), refused.clone()));
                blocked += refused.iter().filter(|r| **r).count();
                moved += pulled.iter().filter(|d| d[0] != 0.0).count();
            }
            for threads in [1, 3, 8] {
                let mut s = start.clone();
                s.threads = threads;
                let (mut pulled, mut refused) = (pull.clone(), vec![false; pull.len()]);
                let mut tries = Tries::new(3.0, false, Layout::default(), &s);
                tries.rule = rule;
                tries.begin(&s);
                for (k, dt) in [0.5, 0.25, 0.125].into_iter().enumerate() {
                    step(&mut s, &mut tries, &mut pulled, &mut refused, dt);
                    assert!(
                        s.at == steps[k].0,
                        "case {case}, try {k}, {threads} threads"
                    );
                    assert!(pulled == steps[k].1 && refused == steps[k].2);
                    tries.take_back(&mut s);
                }
            }
        }
        assert!(blocked > 1000 && moved > 10_000, "{blocked} {moved}");
    }

    /// Steps one after the other, short ones and a few long ones among them, on crumpled balls some of whose faces were taken out: beside the
    /// plain way, whose table is filled anew for each. The pairs near each other are kept over them.
    #[test]
    fn many_steps_beside_the_plain_ones() {
        let mut state = 23u32;
        let mut draw = || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 8) as f32 / (1 << 24) as f32
        };
        let (mut blocked, mut kept, mut strays) = (0, 0, 0);
        for case in 0..8 {
            let mut start = ball([14, 40][case % 2], [0.5, 1.0][case / 2 % 2], &mut draw);
            for f in 0..start.mesh.faces().len() {
                if case >= 4 && draw() < 0.03 {
                    start.rip_face(f);
                }
            }
            let rule = Rule {
                longest: 0.1,
                voxel: 0.7371,
                short: true,
            };
            let n = start.vertices();
            let pulls: Vec<Vec<Four>> = (0..14)
                .map(|_| {
                    let size = 0.02 + 0.03 * draw();
                    let pull = (0..n).map(|v| {
                        // (some go far)
                        let size = if v % 97 == 3 { 1.0 } else { size };
                        let d = [0; 3].map(|_| 2.0 * size * (draw() - 0.5));
                        [d[0], d[1], d[2], 0.0]
                    });
                    pull.collect()
                })
                .collect();
            let mut want = start.clone();
            let mut steps = Vec::new();
            for pull in &pulls {
                let (mut pulled, mut refused) = (pull.clone(), vec![false; n]);
                let mut listing = plain::Listing::new(rule.voxel.into());
                listing.fill(&want);
                plain::step(
                    &mut want,
                    &mut listing,
                    &mut pulled,
                    &mut refused,
                    rule.longest,
                    (0.5, 0.01, false),
                );
                blocked += refused.iter().filter(|r| **r).count();
                steps.push((want.at.clone(), refused));
            }
            for threads in [1, 3] {
                let mut s = start.clone();
                s.threads = threads;
                let mut tries = Tries::new(3.0, false, Layout::default(), &s);
                for (k, pull) in pulls.iter().enumerate() {
                    tries.rule = rule;
                    tries.begin(&s);
                    let (mut pulled, mut refused) = (pull.clone(), vec![false; n]);
                    let before = tries.nearby.as_ref().map(|n| n.at.clone());
                    step(&mut s, &mut tries, &mut pulled, &mut refused, 0.5);
                    let same = s.at == steps[k].0 && refused == steps[k].1;
                    assert!(same, "case {case}, step {k}, {threads} threads");
                    if let Some(n) = tries
                        .nearby
                        .as_ref()
                        .filter(|n| before.as_ref() == Some(&n.at))
                    {
                        kept += 1;
                        let far =
                            |(p, q): (&Four, &Four)| (0..3).any(|k| (p[k] - q[k]).abs() > n.room);
                        let at = tries.layout.arranged(&s.at, 1);
                        strays += at.iter().zip(&n.at).filter(|&pair| far(pair)).count();
                    }
                }
            }
        }
        assert!(
            blocked > 100 && kept > 60 && strays > 60,
            "{blocked} {kept} {strays}"
        );
    }
}
