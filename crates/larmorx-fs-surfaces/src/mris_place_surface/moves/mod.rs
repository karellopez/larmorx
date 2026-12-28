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
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use larmorx_core::wide::{self, Kernel};
use larmorx_fs_surf::Mesh;
use larmorx_fs_surf::closeby::{Bounds, Pair};
use larmorx_fs_surf::crossing::{
    Triangle, VERGE, Voxel, around, corners, voxel_as_wide, voxels_as_wide, whole_voxels_as_wide,
};
use larmorx_fs_surf::lanes::{LANES, Many, Number, Triple, cross, less};
use larmorx_fs_surf::mesh::Corner;
use larmorx_fs_surf::shape::{Four, Shape};
use larmorx_fs_surf::threads::{each, pieces};

mod bundles;
mod plain;
mod turns;

use bundles::{Areas, Bundles};
use turns::{End, Given, Spot, Turns};

/// What a program's step is like: the longest move of a vertex in one of them, and the width of the voxels of FreeSurfer's table, mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Rule {
    pub longest: f64,
    pub voxel: f32,
}

impl Default for Rule {
    /// The placement's.
    fn default() -> Rule {
        Rule {
            // (a number of single precision)
            longest: 0.3f32.into(),
            voxel: 1.0,
        }
    }
}
/// So many vertices or faces are given to a thread together: few enough that all threads come to an end at the same time.
const SOME: usize = 2048;

/// A list of `n` things, each made from its number, on up to `threads` threads.
#[inline(always)]
fn filled<T: Copy + Default + Send>(
    threads: usize,
    n: usize,
    make: impl Fn(usize) -> T + Sync,
) -> Vec<T> {
    let mut list = vec![T::default(); n];
    each(threads, pieces(&mut list, SOME), |(first, to)| {
        for (i, to) in to.iter_mut().enumerate() {
            *to = make(first + i);
        }
    });
    list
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

/// A place's number along Hilbert's curve through a cube of 512 mm around the origin, in steps of half a millimetre: places that follow
/// each other on it are never far apart.
fn along_curve(p: [f32; 3]) -> u32 {
    const BITS: u32 = 10;
    let mut x = p.map(|c| (((c + 256.0) * 2.0) as u32).min((1 << BITS) - 1));
    // (Skilling 2004: the axes' numbers turned into the curve's, whose bits stand side by side in the three)
    for b in (1..BITS).rev() {
        let below = (1 << b) - 1;
        for i in 0..3 {
            if x[i] >> b & 1 == 1 {
                x[0] ^= below;
            } else {
                let t = (x[0] ^ x[i]) & below;
                x[0] ^= t;
                x[i] ^= t;
            }
        }
    }
    x[1] ^= x[0];
    x[2] ^= x[1];
    let turned = (1..BITS)
        .filter(|b| x[2] >> b & 1 == 1)
        .fold(0, |t, b| t ^ ((1 << b) - 1));
    let x = x.map(|c| c ^ turned);
    (0..BITS)
        .rev()
        .fold(0, |k, b| x.iter().fold(k, |k, c| k << 1 | (c >> b & 1)))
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

    pub fn new(s: &Shape) -> Layout {
        let n = s.vertices();
        // both along a curve through space, so that what follows each other lies together ([`bundles`])
        let mut order: Vec<(u32, u32)> = (s.at.iter().zip(0..))
            .map(|(p, v)| (along_curve([p[0], p[1], p[2]]), v))
            .collect();
        order.sort_unstable();
        let old_of: Vec<u32> = order.into_iter().map(|(_, v)| v).collect();
        let mut new_of = vec![0; n];
        for (i, &v) in old_of.iter().enumerate() {
            new_of[v as usize] = i as u32;
        }
        // (the faces by their middles)
        let mut faces: Vec<(u32, [u32; 3], bool)> = (s.mesh.faces().iter().enumerate())
            .map(|(k, f)| {
                let t = f.map(|v| s.at[v as usize]);
                let middle = [0, 1, 2].map(|k| (t[0][k] + t[1][k] + t[2][k]) / 3.0);
                let own = f.map(|v| new_of[v as usize]);
                (along_curve(middle), own, s.is_face_ripped(k))
            })
            .collect();
        faces.sort_unstable();
        let out = faces.iter().map(|f| f.2).collect();
        let faces = faces.into_iter().map(|f| f.1).collect();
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
    bundles: Bundles,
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
        let wide = self.rule.voxel.into();
        // (a face is in its second and third corners' voxels, whatever its walk meets on the way)
        if self.done.is_empty() {
            let ends = |t: &Triangle| [voxel_as_wide(t[1], wide), voxel_as_wide(t[2], wide)];
            let (a, b) = (ends(t), ends(u));
            if a.contains(&b[0]) || a.contains(&b[1]) {
                return true;
            }
        }
        let (mut a, mut b) = (Vec::new(), Vec::new());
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

/// A vertex's step: `dt` times its pull, not longer than `longest`; the fourth number is the step's length.
#[inline(always)]
fn one_step(d: &Four, dt: f32, longest: f64) -> Four {
    let e = [dt * d[0], dt * d[1], dt * d[2]];
    let long = f64::from(((e[0] * e[0] + e[1] * e[1]) + e[2] * e[2]).sqrt());
    if long > longest {
        let by = longest / long;
        let [x, y, z] = e.map(|c| (f64::from(c) * by) as f32);
        [x, y, z, longest as f32]
    } else {
        // (one that is no number is as long as can be)
        [e[0], e[1], e[2], long.min(longest) as f32]
    }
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

/// Whether a vertex may find a neighbour closer than `close` when its turn comes. A neighbour is then where it was or where its step ends,
/// unless it may be turned aside itself, which [`all_tight`] looks after.
#[inline(always)]
fn is_tight(near: &Layout, at: &[Four], step: &[Four], close: f32, v: usize) -> bool {
    let p = &at[v];
    let square = |e: [f32; 3]| e[0] * e[0] + e[1] * e[1] + e[2] * e[2];
    near.around(v).iter().any(|&w| {
        let (q, o) = (&at[w as usize], &step[w as usize]);
        let e = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
        // (nearly all are further away than that and the step together)
        let reach = close + o[3];
        square(e) <= reach * reach * 1.001
            && (square(e) <= close * close
                || square([e[0] + o[0], e[1] + o[1], e[2] + o[2]]) <= close * close)
    })
}

/// Beside the vertices that are tight those that a neighbour of theirs may come too near to where it is turned aside.
fn all_tight(near: &Layout, at: &[Four], step: &[Four], close: f32, tight: &mut [bool]) {
    let mut open: Vec<u32> = Vec::new();
    for (k, some) in tight.chunks(64).enumerate() {
        // (hardly one of them)
        if some.iter().fold(false, |a, b| a | b) {
            let all = some.iter().zip(64 * k as u32..);
            open.extend(all.filter(|(t, _)| **t).map(|(_, v)| v));
        }
    }
    while let Some(w) = open.pop() {
        let q = at[w as usize];
        for &v in near.around(w as usize) {
            let u = v as usize;
            let p = &at[u];
            let e = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
            let far = (e[0] * e[0] + e[1] * e[1] + e[2] * e[2]).sqrt();
            if !tight[u] && !near.still[u] && far <= close + step[w as usize][3] {
                tight[u] = true;
                open.push(v);
            }
        }
    }
}

/// The order of the moves: part by part the vertices that see none of another part's, then the others, each list by number. Gives each
/// vertex's turn, by the layout's numbers, and the first of a vertex of no part. `all`: the box around the ways of all vertices; `way_of`: one's
/// way. The verge grows with the distance `touching`, so with the volume's voxels (observed: 1.3 mm).
fn order(
    near: &Layout,
    all: Bounds,
    way_of: impl Fn(usize) -> Bounds + Sync,
    touching: f32,
    threads: usize,
) -> (plain::Parts, Vec<u32>, u32) {
    let n = near.new_of.len();
    let long: [f32; 3] = std::array::from_fn(|k| (all.high[k] - all.low[k]) / PARTS as f32);
    let verge = long.map(|l| (f64::from(l) * 0.02) as f32 + touching);
    const NONE: u8 = 255;
    const CELLS: usize = PARTS * PARTS * PARTS;
    // the part a vertex stays in with its verge. A face's lowest and highest corners lie in one part when its vertices' do: the part of a
    // coordinate never falls as the coordinate grows
    let of = filled(threads, n, |v| {
        let b = way_of(v);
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
    let faces = near.faces();
    let of_face = filled(threads, faces.len(), |f| {
        let [a, b, c] = faces[f].map(|v| of[v as usize]);
        if a == b && a == c { a } else { NONE }
    });
    // the list a vertex goes into: its part's when all of its faces lie in it, the last when not, none when it stays
    let list_of = filled(threads, n, |v| {
        let own = of[v];
        if near.still[v] {
            NONE
        } else if own != NONE && near.star(v as u32).iter().all(|c| of_face[c.face()] == own) {
            own
        } else {
            CELLS as u8
        }
    });
    // (by the file's numbers: how many of each list every piece holds, then where its own begin)
    let by_file = filled(threads, n, |v| list_of[near.new_of[v] as usize]);
    let mut counts = vec![[0u32; CELLS + 1]; n.div_ceil(SOME)];
    each(threads, pieces(&mut counts, 1), |(k, to)| {
        for &list in &by_file[k * SOME..n.min((k + 1) * SOME)] {
            if list != NONE {
                to[0][usize::from(list)] += 1;
            }
        }
    });
    let mut next = 0;
    let mut border = 0;
    for list in 0..=CELLS {
        border = next;
        for c in &mut counts {
            next += std::mem::replace(&mut c[list], next);
        }
    }
    let mut turns = vec![NEVER; n];
    let jobs = pieces(&mut turns, SOME).into_iter().zip(counts);
    each(threads, jobs.collect(), |((first, turns), mut next)| {
        for (turn, &list) in turns.iter_mut().zip(&by_file[first..]) {
            if list != NONE {
                let next = &mut next[usize::from(list)];
                *turn = *next;
                *next += 1;
            }
        }
    });
    let parts = plain::Parts {
        low: all.low,
        long,
        verge,
    };
    (parts, near.arranged(&turns, threads), border)
}

/// For each face, the faces that could be in its way.
struct Ahead {
    /// The faces in spans of [`SPAN`], each with its own lists.
    spans: Vec<Span>,
}

#[derive(Clone, Default)]
struct Span {
    start: Vec<u32>,
    /// Each face's number and corners.
    items: Vec<[u32; 4]>,
}

const SPAN: usize = 1 << 12;

impl Ahead {
    fn new(near: &Layout, pairs: &[Vec<Pair>], threads: usize) -> Ahead {
        // (faces that were taken out are in nobody's way)
        let (faces, out) = (near.faces(), &near.out);
        let count = out.len().div_ceil(SPAN);
        // each piece of the pairs dealt out to the spans, both ways round
        let some: Vec<&[Pair]> = pairs.iter().flat_map(|p| p.chunks(8192)).collect();
        let mut dealt: Vec<Vec<Vec<Pair>>> = vec![Vec::new(); some.len()];
        each(threads, pieces(&mut dealt, 1), |(k, to)| {
            let mut lists: Vec<Vec<Pair>> = vec![Vec::new(); count];
            for &[f, g] in some[k] {
                for (f, g) in [(f, g), (g, f)] {
                    if !out[g as usize] {
                        lists[f as usize / SPAN].push([f, g]);
                    }
                }
            }
            to[0] = lists;
        });
        let mut spans = vec![Span::default(); count];
        each(threads, pieces(&mut spans, 1), |(k, to)| {
            let own = || dealt.iter().flat_map(|lists| &lists[k]);
            let place = |f: u32| f as usize - k * SPAN;
            let mut start = vec![0u32; SPAN + 2];
            for [f, _] in own() {
                start[place(*f) + 2] += 1;
            }
            for i in 2..start.len() {
                start[i] += start[i - 1];
            }
            let mut items = vec![[0u32; 4]; start[start.len() - 1] as usize];
            for [f, g] in own() {
                let to = &mut start[place(*f) + 1];
                let [a, b, c] = faces[*g as usize];
                items[*to as usize] = [*g, a, b, c];
                *to += 1;
            }
            start.pop();
            to[0] = Span { start, items };
        });
        Ahead { spans }
    }

    #[inline(always)]
    fn of(&self, f: usize) -> &[[u32; 4]] {
        let span = &self.spans[f / SPAN];
        let k = f % SPAN;
        &span.items[span.start[k] as usize..span.start[k + 1] as usize]
    }
}

/// Pairs of faces between which no plane stands for the whole step, wherever each corner is on its way.
struct NotApart<'a> {
    pairs: &'a [Pair],
    faces: &'a [[u32; 3]],
    spots: &'a [Spot],
    tiny: &'a [bool],
    to: &'a mut Vec<Pair>,
}

const NOTHING: Triple<Many> = [Many([0.0; LANES]); 3];

#[inline(always)]
fn lesser(x: f32, y: f32) -> f32 {
    if x < y { x } else { y }
}

#[inline(always)]
fn greater(x: f32, y: f32) -> f32 {
    if x > y { x } else { y }
}

#[inline(always)]
fn dot(a: &Triple<Many>, b: &Triple<Many>) -> Many {
    a[0].mul(b[0]).add(a[1].mul(b[1])).add(a[2].mul(b[2]))
}

/// The corners of up to sixteen things of `N` vertices: their places, their steps' ends, and how much further they may go.
#[inline(always)]
fn gather<const N: usize>(
    spots: &[Spot],
    corners: impl Iterator<Item = [u32; N]>,
) -> ([Triple<Many>; N], [Triple<Many>; N], [Many; N]) {
    // (whole rows first, turned round then: number by number it takes three times as long)
    let mut rows = [[[[0f32; 4]; LANES]; 2]; N];
    for (l, corners) in corners.enumerate().take(LANES) {
        for c in 0..N {
            let Spot([p, q]) = &spots[corners[c] as usize];
            rows[c][0][l] = *p;
            rows[c][1][l] = *q;
        }
    }
    let (mut at, mut end, mut more) = ([NOTHING; N], [NOTHING; N], [NOTHING[0]; N]);
    for c in 0..N {
        let turned = |of: &[Four; LANES]| {
            let mut t = [[0f32; LANES]; 4];
            for l in 0..LANES {
                t[0][l] = of[l][0];
                t[1][l] = of[l][1];
                t[2][l] = of[l][2];
                t[3][l] = of[l][3];
            }
            t.map(Many)
        };
        let [x, y, z, _] = turned(&rows[c][0]);
        at[c] = [x, y, z];
        let [x, y, z, far] = turned(&rows[c][1]);
        end[c] = [x, y, z];
        more[c] = far;
    }
    (at, end, more)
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
            let (mut at, mut end, more) = gather::<6>(self.spots, corners);
            let origin = at[0];
            for p in at.iter_mut().chain(&mut end) {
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
                    let (p, q) = (dot(n, &at[c]).0, dot(n, &end[c]).0);
                    let r = more[c].mul(long).0;
                    let (low, high) = (&mut low[c / 3], &mut high[c / 3]);
                    for l in 0..LANES {
                        low[l] = lesser(lesser(p[l], q[l]) - r[l], low[l]);
                        high[l] = greater(greater(p[l], q[l]) + r[l], high[l]);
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
    // (a try begins where the step did)
    let at = &tries.start;
    let longest = tries.rule.longest;
    let step_of = |v: usize| one_step(&pull[near.old_of[v] as usize], dt, longest);
    let mut step = vec![[0f32; 4]; at.len()];
    let mut boxes = vec![Bounds::NONE; at.len().div_ceil(SOME)];
    let jobs = pieces(&mut step, SOME).into_iter().zip(&mut boxes);
    each(threads, jobs.collect(), |((first, step), all)| {
        for (i, to) in step.iter_mut().enumerate() {
            let v = first + i;
            let o = step_of(v);
            *all = all.and(&way(&at[v], &o));
            // (a still vertex's step counts for the order alone)
            if !near.still[v] {
                *to = o;
            }
        }
    });
    let all = boxes.iter().fold(Bounds::NONE, |a, b| a.and(b));
    let way_of = |v: usize| {
        if near.still[v] {
            way(&at[v], &step_of(v))
        } else {
            way(&at[v], &step[v])
        }
    };
    let (parts, turns, border) = order(near, all, way_of, tries.touching, threads);
    tries.turn = turns;
    // T:mv-order
    let (near, at) = (&tries.layout, &tries.start);
    let faces = near.faces();
    let close = tries.touching + 1e-3;
    let mut tight = vec![false; step.len()];
    each(threads, pieces(&mut tight, SOME), |(first, tight)| {
        for (i, tight) in tight.iter_mut().enumerate() {
            let v = first + i;
            *tight = !near.still[v] && is_tight(near, at, &step, close, v);
        }
    });
    all_tight(near, at, &step, close, &mut tight);
    let spots = filled(threads, step.len(), |v| {
        let (p, o) = (&at[v], &step[v]);
        // a step turned aside by a vertex too near ends elsewhere, no further away
        let aside = if tight[v] { o[3] + 1e-3 } else { 0.0 };
        Spot([
            [p[0], p[1], p[2], f32::from_bits(tries.turn[v])],
            [p[0] + o[0], p[1] + o[1], p[2] + o[2], aside],
        ])
    });
    // T:mv-tight
    let mut bundles = std::mem::take(&mut tries.bundles);
    let whole = |f: &[u32; 3], b: Bounds| tries.whole_voxels(f, b.grown(-VERGE / 2.0));
    let Areas { tiny, kept } = bundles.renew(faces, &spots, whole, threads);
    // T:mv-boxes
    let keep = |pairs: &[Pair], to: &mut Vec<Pair>| {
        wide::run(NotApart {
            pairs,
            faces,
            spots: &spots,
            tiny: &tiny,
            to,
        });
    };
    let pairs = bundles.pairs(threads, keep);
    // T:mv-pairs
    let ahead = Ahead::new(near, &pairs, threads);
    drop(pairs);
    // T:mv-ahead
    let turns = Turns::new(
        Given {
            near,
            tries,
            spots: &spots,
            step: &step,
            ahead: &ahead,
            bundles: &bundles,
            tiny: &tiny,
            kept: &kept,
            tight: &tight,
            parts: &parts,
            border,
        },
        threads,
    );
    // T:mv-free
    turns.settle(threads);
    // T:mv-turns
    if turns.is_away() {
        drop(turns);
        tries.bundles = bundles;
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
    let mut moved = vec![[0f32; 4]; s.at.len()];
    let jobs = pieces(&mut moved, SOME)
        .into_iter()
        .zip(pull.chunks_mut(SOME))
        .zip(refused.chunks_mut(SOME));
    let begun = &*s;
    each(
        threads,
        jobs.collect(),
        |(((first, moved), pull), refused)| {
            for (i, q) in moved.iter_mut().enumerate() {
                let p = &begun.at[first + i];
                *q = *p;
                // (one that stays keeps the last step it made)
                if begun.is_ripped(first + i) {
                    continue;
                }
                let v = near.new_of[first + i];
                let (end, made, blocked) = match turns.end(v) {
                    End::Whole => {
                        let o = one_step(&pull[i], dt, longest);
                        ([p[0] + o[0], p[1] + o[1], p[2] + o[2]], o, false)
                    }
                    End::Stays => ([p[0], p[1], p[2]], [0.0; 4], true),
                    End::Aside([q, d]) => (q, [d[0], d[1], d[2], 0.0], false),
                };
                *q = [end[0], end[1], end[2], p[3]];
                pull[i] = [made[0], made[1], made[2], 0.0];
                refused[i] = blocked;
            }
        },
    );
    drop(turns);
    tries.bundles = bundles;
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
    /// plain way, whose table is filled anew for each.
    #[test]
    fn many_steps_beside_the_plain_ones() {
        let mut state = 23u32;
        let mut draw = || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 8) as f32 / (1 << 24) as f32
        };
        let mut blocked = 0;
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
                    step(&mut s, &mut tries, &mut pulled, &mut refused, 0.5);
                    let same = s.at == steps[k].0 && refused == steps[k].1;
                    assert!(same, "case {case}, step {k}, {threads} threads");
                }
            }
        }
        assert!(blocked > 100, "{blocked}");
    }
}
