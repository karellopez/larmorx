// SPDX-License-Identifier: Apache-2.0
//! The Voronoi diagram of the control points and the soap bubble (`specs/freesurfer-filter.md` §24):
//! `MRIbuildVoronoiDiagram`, `MRIsoapBubble`.
//!
//! The diagram grows in layers. FreeSurfer passes four times over the volume for each; here a layer is the list of
//! its voxels, slice by slice, and each voxel is reached once. The soap bubble's pass is a mean of 27
//! voxels whose sum, in single precision, keeps its order: the sums of a row's voxels run side by side. Its two volumes
//! change places after a pass instead of one being copied into the other.

use larmorx_core::defects::{FS_583, FS_585, FS_586};
use larmorx_core::parallel::resolve_threads;
use larmorx_core::wide::{self, Kernel};

use super::{Elem, F32, I16, U8, each, extents, frame, frame_mut, map, plain};
use crate::clib::printf::sprintf_f64;
use crate::diag::double_to_int;
use crate::mri::geom::DIAG_SHOW;
use crate::mri::{Mri, Region, types};
use crate::process::{DIAG_VERBOSE, Process, Stop, codes};
use crate::sse;
use crate::volume::{Dst, VolOut, Vols};

/// The control volume's values.
pub const CONTROL_NONE: i32 = 0;
pub const CONTROL_MARKED: i32 = 1;
pub const CONTROL_TMP: i32 = 2;
pub const CONTROL_NBR: i32 = 3;

const NONE: u8 = 0;
const MARKED: u8 = 1;
const TMP: u8 = 2;
const NBR: u8 = 3;

/// How a mean becomes a voxel.
#[derive(Clone, Copy, PartialEq)]
enum Store {
    Float,
    /// `nint`.
    Round,
    /// Truncated.
    Truncate,
}

/// A pass's largest change, and how large its values are.
#[derive(Clone, Copy, Debug, Default)]
struct Change {
    most: f32,
    largest: f32,
}

impl Change {
    fn or(self, other: Change) -> Change {
        let more = |a: f32, b: f32| if b > a { b } else { a };
        Change {
            most: more(self.most, other.most),
            largest: more(self.largest, other.largest),
        }
    }
}

/// A row of the soap bubble's pass: the mean over the 27 voxels around each one, `rows[..][x + dx]` for the 3 columns `dx` of each row
/// in turn; a control point keeps its value.
struct Mean27<'a> {
    /// The nine rows, a column before and one after the voxels included.
    rows: &'a [&'a [[u8; 4]]; 9],
    /// The voxels' values now, and whether each is a control point.
    old: &'a [[u8; 4]],
    control: &'a [u8],
    out: &'a mut [[u8; 4]],
    /// Whether the changes are FreeSurfer's to the last digit (against the mean in double), or in single precision.
    exact: bool,
}

impl Mean27<'_> {
    /// `T` voxels from `x` on: every loop of a length the compiler knows.
    #[inline(always)]
    fn block<const T: usize>(&mut self, x: usize, change: &mut Change) {
        let mut sum = [0f32; T];
        for r in self.rows {
            for dx in 0..3 {
                let v: &[[u8; 4]; T] = r[x + dx..x + dx + T].try_into().expect("a block");
                for (s, v) in sum.iter_mut().zip(v) {
                    *s += f32::from_le_bytes(*v);
                }
            }
        }
        let old: &[[u8; 4]; T] = self.old[x..x + T].try_into().expect("a block");
        let c: &[u8; T] = self.control[x..x + T].try_into().expect("a block");
        let out: &mut [[u8; 4]; T] = (&mut self.out[x..x + T]).try_into().expect("a block");
        let (mut far, mut large) = ([0f32; T], [0f32; T]);
        for i in 0..T {
            let was = f32::from_le_bytes(old[i]);
            let new = if c[i] == MARKED { was } else { sum[i] / 27.0 };
            out[i] = new.to_le_bytes();
            far[i] = (new - was).abs();
            large[i] = new.abs();
        }
        if self.exact {
            for i in 0..T {
                let was = f32::from_le_bytes(old[i]);
                let d = (f64::from(sum[i]) / 27.0 - f64::from(was)).abs() as f32;
                far[i] = if c[i] == MARKED { 0.0 } else { d };
            }
        }
        // (a NaN is no change)
        let most = |v: &[f32; T], from: f32| {
            let mut m = [from; 16];
            for part in v.chunks(16) {
                for (m, &v) in m.iter_mut().zip(part) {
                    *m = if v > *m { v } else { *m };
                }
            }
            m.into_iter().fold(from, |a, b| if b > a { b } else { a })
        };
        change.most = most(&far, change.most);
        change.largest = most(&large, change.largest);
    }
}

impl Kernel for Mean27<'_> {
    type Out = Change;
    #[inline(always)]
    fn run<const BYTES: usize>(mut self) -> Change {
        let w = self.out.len();
        let mut change = Change::default();
        let mut x = 0;
        while x + 64 <= w {
            self.block::<64>(x, &mut change);
            x += 64;
        }
        while x + 16 <= w {
            self.block::<16>(x, &mut change);
            x += 16;
        }
        while x < w {
            self.block::<1>(x, &mut change);
            x += 1;
        }
        change
    }
}

/// Some passes of the soap bubble over a volume, several at a time: a slice goes through all of them while it is in the processor's own memory.
struct Passes<'a> {
    n: [usize; 3],
    control: &'a [u8],
    exact: bool,
}

/// A slice of a pass: the voxels' values around it, the part it changes.
struct SliceOf<'a> {
    /// The slices before, at and after it as they were (the edge's own standing for one past it).
    around: [&'a [[u8; 4]]; 3],
    /// The values a change is measured from, when they are not the slice's before.
    old: Option<&'a [[u8; 4]]>,
    z: usize,
    part: &'a [std::ops::Range<usize>; 3],
}

impl Passes<'_> {
    fn slice(&self, s: &SliceOf, out: &mut [[u8; 4]]) -> Change {
        let [w, h, _] = self.n;
        let (x0, x1) = (s.part[0].start, s.part[0].end);
        let old = s.old.unwrap_or(s.around[1]);
        let control = &self.control[s.z * w * h..][..w * h];
        let mut change = Change::default();
        for y in s.part[1].clone() {
            let rows: [&[[u8; 4]]; 9] = std::array::from_fn(|k| {
                let y = (y + k % 3).saturating_sub(1).min(h - 1);
                &s.around[k / 3][y * w..(y + 1) * w]
            });
            let mut some = |refs: &[&[[u8; 4]]; 9], x: std::ops::Range<usize>| {
                let here = y * w + x.start..y * w + x.end;
                let line = &mut out[here.clone()];
                change = change.or(wide::run(Mean27 {
                    rows: refs,
                    old: &old[here.clone()],
                    control: &control[here.clone()],
                    out: line,
                    exact: self.exact,
                }));
                for (x, o) in line.iter_mut().enumerate() {
                    if f32::from_le_bytes(*o).is_nan() && control[here.start + x] != MARKED {
                        let s = refs
                            .iter()
                            .flat_map(|r| (0..3).map(move |k| r[x + k]))
                            .fold(0.0, |s, v| sse::add32(s, f32::from_le_bytes(v)));
                        *o = sse::div32(s, 27.0).to_le_bytes();
                    }
                }
            };
            // the voxels with a column on each side, then the row's ends, whose own column stands for the one past them
            let inside = x0.max(1)..x1.min(w - 1);
            if !inside.is_empty() {
                let r = inside.start - 1..inside.end + 1;
                some(&rows.map(|row| &row[r.clone()]), inside);
            }
            let ends = [0, w - 1];
            for &x in &ends[..if w > 1 { 2 } else { 1 }] {
                if (x0..x1).contains(&x) {
                    let three =
                        rows.map(|row| [row[x.saturating_sub(1)], row[x], row[(x + 1).min(w - 1)]]);
                    some(&three.each_ref().map(|t| &t[..]), x..x + 1);
                }
            }
        }
        change
    }

    /// The passes over the parts `parts`, one after the other, from `from` into `to`, which has the same values outside the parts; each
    /// pass's change.
    fn run(
        &self,
        from: &[[u8; 4]],
        to: &mut [[u8; 4]],
        parts: &[[std::ops::Range<usize>; 3]],
        threads: usize,
    ) -> Vec<Change> {
        let [w, h, d] = self.n;
        let slice = w * h;
        let last = parts.len() - 1;
        // each thread takes a slab, and does again what its neighbours do for the slices around it
        let share = d.div_ceil(resolve_threads(threads)).max(1);
        let jobs = to.chunks_mut(share * slice).enumerate().collect();
        let changes = map(threads, jobs, |(k, out): (usize, &mut [[u8; 4]])| {
            let mine = k * share..((k + 1) * share).min(d);
            // the last three slices of every pass but the last
            let mut kept = vec![vec![[0u8; 4]; 3 * slice]; last];
            let mut changes = vec![Change::default(); parts.len()];
            for step in mine.start.saturating_sub(last)..mine.end + last {
                for (p, part) in parts.iter().enumerate() {
                    let more = last - p;
                    let Some(z) = step.checked_sub(p) else { break };
                    if z < mine.start.saturating_sub(more) || z >= (mine.end + more).min(d) {
                        continue;
                    }
                    let (before, after) = kept.split_at_mut(p);
                    let of = |z: usize| -> &[[u8; 4]] {
                        match before.last() {
                            Some(kept) => &kept[z % 3 * slice..][..slice],
                            None => &from[z * slice..][..slice],
                        }
                    };
                    let around = [of(z.saturating_sub(1)), of(z), of((z + 1).min(d - 1))];
                    let out = match after.first_mut() {
                        Some(kept) => {
                            let out = &mut kept[z % 3 * slice..][..slice];
                            out.copy_from_slice(around[1]);
                            out
                        }
                        None => &mut out[(z - mine.start) * slice..][..slice],
                    };
                    if !part[2].contains(&z) {
                        continue;
                    }
                    let old = None;
                    let s = SliceOf {
                        around,
                        old,
                        z,
                        part,
                    };
                    let change = self.slice(&s, out);
                    if mine.contains(&z) {
                        changes[p] = changes[p].or(change);
                    }
                }
            }
            changes
        });
        changes
            .into_iter()
            .fold(vec![Change::default(); parts.len()], |all, c| {
                all.into_iter().zip(c).map(|(a, b)| a.or(b)).collect()
            })
    }
}

/// A slice's control points for the means of their 5 x 5 x 5 neighbourhoods: the values, +0 for every other voxel, each row with two
/// columns more on each side (the edge's own), and how many there are in the 5 x 5 around each voxel.
struct Marked {
    values: Vec<f32>,
    count: Vec<u8>,
}

impl Marked {
    fn new(w: usize, h: usize) -> Marked {
        Marked {
            values: vec![0.0; (w + 4) * h],
            count: vec![0; w * h],
        }
    }

    fn fill(&mut self, v: &[[u8; 4]], control: &[u8], w: usize) {
        let h = control.len() / w;
        let mut across = vec![0u8; w * h];
        let mut marks = vec![0u8; w + 4];
        let ends = |row: usize, k: usize| row + k.saturating_sub(2).min(w - 1);
        for y in 0..h {
            let row = y * w;
            let to = &mut self.values[y * (w + 4)..][..w + 4];
            for ((to, v), &c) in to[2..]
                .iter_mut()
                .zip(&v[row..row + w])
                .zip(&control[row..])
            {
                let on = u32::from(c == MARKED).wrapping_neg();
                *to = f32::from_bits(u32::from_le_bytes(*v) & on);
            }
            for (m, &c) in marks[2..].iter_mut().zip(&control[row..row + w]) {
                *m = u8::from(c == MARKED);
            }
            for k in [0, 1, w + 2, w + 3] {
                let i = ends(0, k) + 2;
                (to[k], marks[k]) = (to[i], marks[i]);
            }
            for (x, n) in across[row..row + w].iter_mut().enumerate() {
                let m: &[u8; 5] = marks[x..x + 5].try_into().expect("five");
                *n = m[0] + m[1] + m[2] + m[3] + m[4];
            }
        }
        for y in 0..h {
            let to = &mut self.count[y * w..(y + 1) * w];
            to.fill(0);
            for k in 0..5 {
                let row = (y + k).saturating_sub(2).min(h - 1) * w;
                for (to, &n) in to.iter_mut().zip(&across[row..row + w]) {
                    *to += n;
                }
            }
        }
    }
}

/// The means of a row's control points within two voxels: into the voxels that are none and have one.
struct Mean125<'a> {
    /// The 25 rows' values, two columns before and two after the voxels included; the five slices' counts.
    rows: &'a [&'a [f32]; 25],
    counts: &'a [&'a [u8]; 5],
    control: &'a [u8],
    out: &'a mut [[u8; 4]],
}

impl Mean125<'_> {
    #[inline(always)]
    fn block<const T: usize>(&mut self, x: usize, most: &mut f32) {
        let mut sum = [0f32; T];
        for r in self.rows {
            for dx in 0..5 {
                let v: &[f32; T] = r[x + dx..x + dx + T].try_into().expect("a block");
                for (s, v) in sum.iter_mut().zip(v) {
                    *s += *v;
                }
            }
        }
        let mut count = [0u8; T];
        for c in self.counts {
            let c: &[u8; T] = c[x..x + T].try_into().expect("a block");
            for (n, c) in count.iter_mut().zip(c) {
                *n += *c;
            }
        }
        let c: &[u8; T] = self.control[x..x + T].try_into().expect("a block");
        let out: &mut [[u8; 4]; T] = (&mut self.out[x..x + T]).try_into().expect("a block");
        let mut far = [0f32; T];
        for i in 0..T {
            let was = f32::from_le_bytes(out[i]);
            let takes = (c[i] != MARKED) & (count[i] != 0);
            let mean = sum[i] / f32::from(count[i].max(1));
            let new = if takes { mean } else { was };
            far[i] = (new - was).abs();
            out[i] = if takes { mean.to_le_bytes() } else { out[i] };
        }
        for d in far {
            *most = if d > *most { d } else { *most };
        }
    }
}

impl Kernel for Mean125<'_> {
    /// The largest change.
    type Out = f32;
    #[inline(always)]
    fn run<const BYTES: usize>(mut self) -> f32 {
        let w = self.out.len();
        let (mut most, mut x) = (0f32, 0);
        while x + 64 <= w {
            self.block::<64>(x, &mut most);
            x += 64;
        }
        while x + 16 <= w {
            self.block::<16>(x, &mut most);
            x += 16;
        }
        while x < w {
            self.block::<1>(x, &mut most);
            x += 1;
        }
        most
    }
}

/// is turned inside out; it opens as it grows.)
#[derive(Clone, Copy)]
struct Bounds {
    lo: [i32; 3],
    hi: [i32; 3],
}

impl Bounds {
    fn of(b: &Region, by: i32) -> Bounds {
        let (at, size) = ([b.x, b.y, b.z], [b.dx, b.dy, b.dz]);
        Bounds {
            lo: std::array::from_fn(|k| at[k] - by),
            hi: std::array::from_fn(|k| at[k] + size[k] + by),
        }
    }

    /// The part inside a volume, empty ranges for none.
    fn within(&self, n: [usize; 3]) -> [std::ops::Range<usize>; 3] {
        let r: [std::ops::Range<usize>; 3] = std::array::from_fn(|k| {
            let lo = self.lo[k].clamp(0, n[k] as i32);
            lo as usize..self.hi[k].clamp(lo, n[k] as i32) as usize
        });
        if r.iter().any(|r| r.is_empty()) {
            [0..0, 0..0, 0..0]
        } else {
            r
        }
    }

    fn grow(&mut self) {
        for k in 0..3 {
            self.lo[k] -= 1;
            self.hi[k] += 1;
        }
    }
}

/// The layers of the diagram. A row of voxels is a row of bits in three sets: without a mark, in the layer, marked (this one as bytes too, for
/// the means made side by side).
struct Layers {
    n: [usize; 3],
    /// Words a row (one more than its bits need).
    words: usize,
    none: Vec<u64>,
    layer: Vec<u64>,
    marked: Vec<u64>,
    mark: Vec<u8>,
    /// The first and the end row of each slice that the layer reaches.
    rows: Vec<std::ops::Range<usize>>,
}

/// One slice of the next layer.
struct Reached {
    bits: Vec<u64>,
    rows: std::ops::Range<usize>,
}

/// The bits of `k` in the marks of a row.
fn bits_of(m: &[u8], k: u8, to: &mut [u64]) -> bool {
    let mut any = 0;
    for (m, to) in m.chunks(64).zip(to) {
        *to = m
            .iter()
            .enumerate()
            .fold(0, |b, (x, &m)| b | u64::from(m == k) << x);
        any |= *to;
    }
    any != 0
}

impl Layers {
    /// The sets of a volume's marks (which it keeps, those [`MARKED`] alone), and the voxels that wait.
    fn new(n: [usize; 3], mut mark: Vec<u8>, threads: usize) -> (Layers, Vec<u64>) {
        let [w, h, d] = n;
        let words = w.div_ceil(64) + 1;
        let size = words * h;
        let mut l = Layers {
            n,
            words,
            none: vec![0; size * d],
            layer: vec![0; size * d],
            marked: vec![0; size * d],
            mark: Vec::new(),
            rows: vec![h..0; d],
        };
        let mut waiting = vec![0; size * d];
        let jobs: Vec<_> = mark
            .chunks_mut(w * h)
            .zip(l.none.chunks_mut(size).zip(l.layer.chunks_mut(size)))
            .zip(l.marked.chunks_mut(size).zip(waiting.chunks_mut(size)))
            .zip(l.rows.iter_mut())
            .collect();
        let waits = map(
            threads,
            jobs,
            |(((mark, (none, layer)), (marked, waiting)), rows)| {
                let mut waits = false;
                for (y, m) in mark.chunks_mut(w).enumerate() {
                    let at = y * words..(y + 1) * words;
                    bits_of(m, NONE, &mut none[at.clone()]);
                    bits_of(m, MARKED, &mut marked[at.clone()]);
                    waits |= bits_of(m, TMP, &mut waiting[at.clone()]);
                    if bits_of(m, NBR, &mut layer[at]) {
                        *rows = rows.start.min(y)..y + 1;
                    }
                    for m in m {
                        *m = u8::from(*m == MARKED);
                    }
                }
                waits
            },
        );
        l.mark = mark;
        (
            l,
            if waits.contains(&true) {
                waiting
            } else {
                Vec::new()
            },
        )
    }

    /// The voxels without a mark that touch the layer in slice `z`, and those that wait there (`waiting`, bits as the rows').
    #[inline(always)]
    fn reached(&self, z: usize, waiting: &[u64]) -> Reached {
        let [_, h, d] = self.n;
        let (words, size) = (self.words, self.words * h);
        let near = z.saturating_sub(1)..(z + 2).min(d);
        let (mut lo, mut hi) = (h, 0);
        for r in &self.rows[near.clone()] {
            if !r.is_empty() {
                (lo, hi) = (lo.min(r.start), hi.max(r.end));
            }
        }
        let mut out = Reached {
            bits: waiting.to_vec(),
            rows: h..0,
        };
        out.bits.resize(size, 0);
        if lo < hi {
            // the three slices joined, then three rows, then three columns
            let mut slices = self.layer[z * size + lo * words..z * size + hi * words].to_vec();
            for zz in near.filter(|&zz| zz != z) {
                for (a, b) in slices.iter_mut().zip(&self.layer[zz * size + lo * words..]) {
                    *a |= b;
                }
            }
            let mut row = vec![0u64; words + 2];
            for y in lo.saturating_sub(1)..(hi + 1).min(h) {
                row.fill(0);
                for yy in y.saturating_sub(1).max(lo)..(y + 2).min(hi) {
                    for (a, b) in row[1..=words].iter_mut().zip(&slices[(yy - lo) * words..]) {
                        *a |= b;
                    }
                }
                let none = &self.none[z * size + y * words..][..words];
                for (k, (o, none)) in out.bits[y * words..][..words]
                    .iter_mut()
                    .zip(none)
                    .enumerate()
                {
                    let (a, b, c) = (row[k], row[k + 1], row[k + 2]);
                    *o |= (b | b << 1 | b >> 1 | a >> 63 | c << 63) & none;
                }
            }
        }
        for (y, r) in out.bits.chunks(words).enumerate() {
            if r.iter().fold(0, |a, b| a | b) != 0 {
                out.rows = out.rows.start.min(y)..y + 1;
            }
        }
        out
    }

    /// The next layer, with the voxels that wait in it (empty: none do); how many voxels it has.
    fn next(&mut self, waiting: &[u64], threads: usize) -> usize {
        let [w, h, d] = self.n;
        let (words, size) = (self.words, self.words * h);
        let l = &*self;
        let new = map(threads, (0..d).collect(), |z| {
            wide::run(Within(|| {
                l.reached(z, waiting.get(z * size..(z + 1) * size).unwrap_or(&[]))
            }))
        });
        let jobs: Vec<_> = self
            .none
            .chunks_mut(size)
            .zip(
                self.layer
                    .chunks_mut(size)
                    .zip(self.marked.chunks_mut(size)),
            )
            .zip(self.mark.chunks_mut(w * h).zip(self.rows.iter_mut()))
            .zip(new)
            .collect();
        map(
            threads,
            jobs,
            |(((none, (layer, marked)), (mark, rows)), new)| {
                let mut n = 0;
                // the layer becomes marked, the voxels reached the layer
                for y in rows.clone() {
                    for k in 0..words {
                        let mut bits = std::mem::take(&mut layer[y * words + k]);
                        marked[y * words + k] |= bits;
                        while bits != 0 {
                            mark[y * w + k * 64 + bits.trailing_zeros() as usize] = MARKED;
                            bits &= bits - 1;
                        }
                    }
                }
                for k in new.rows.start.min(new.rows.end) * words..new.rows.end * words {
                    layer[k] = new.bits[k];
                    none[k] &= !new.bits[k];
                    n += new.bits[k].count_ones() as usize;
                }
                *rows = new.rows;
                n
            },
        )
        .into_iter()
        .sum()
    }
}

/// A closure's work in the widest vectors the processor has.
struct Within<F>(F);

impl<O, F: Fn() -> O> Kernel for Within<F> {
    type Out = O;
    #[inline(always)]
    fn run<const BYTES: usize>(self) -> O {
        (self.0)()
    }
}

/// The means of the layer's voxels of slice `z` that have a marked neighbour (the nearest voxel standing for one past an edge): each one's
/// place in the slice and its mean.
struct SliceMeans<'a, E: Elem> {
    l: &'a Layers,
    v: &'a [E::B],
    z: usize,
}

/// The voxels of a row whose sums run side by side.
const SHELL: usize = 16;

impl<E: Elem> SliceMeans<'_, E> {
    /// The mean of voxel `x` of the row whose nine rows begin at `rows`, one voxel after the other: `term(row, x)` adds a voxel.
    #[inline(always)]
    fn one(&self, rows: &[usize; 9], x: usize) -> Option<f32> {
        let l = self.l;
        let w = l.n[0];
        let (mut sum, mut n) = (0f32, 0i32);
        if x == 0 || x + 1 == w {
            for &row in rows {
                for dx in 0..3 {
                    let i = row + (x + dx).saturating_sub(1).min(w - 1);
                    if l.mark[i] == MARKED {
                        sum += E::get(self.v[i]);
                        n += 1;
                    }
                }
            }
        } else {
            let (word, shift) = ((x - 1) / 64, (x - 1) % 64);
            for &row in rows {
                let m = &l.marked[row / w * l.words + word..][..2];
                let bits = (m[0] >> shift | (m[1] << 1) << (63 - shift)) & 7;
                if bits == 0 {
                    continue;
                }
                let v: &[E::B; 3] = self.v[row + x - 1..row + x + 2]
                    .try_into()
                    .expect("three voxels");
                for (dx, &v) in v.iter().enumerate() {
                    let on = (bits >> dx & 1) as u32;
                    // (a term of +0 changes no sum that began at +0)
                    sum += f32::from_bits(E::get(v).to_bits() & on.wrapping_neg());
                    n += on as i32;
                }
            }
        }
        (n > 0).then(|| sum / n as f32)
    }

    /// [`SliceMeans::one`]'s mean in FreeSurfer's operand order, for a NaN.
    fn ordered(&self, rows: &[usize; 9], x: usize) -> f32 {
        let w = self.l.n[0];
        let (mut sum, mut n) = (0f32, 0i32);
        for &row in rows {
            for dx in 0..3 {
                let i = row + (x + dx).saturating_sub(1).min(w - 1);
                if self.l.mark[i] == MARKED {
                    sum = sse::add32(sum, E::get(self.v[i]));
                    n += 1;
                }
            }
        }
        sse::div32(sum, n as f32)
    }
}

impl<E: Elem> Kernel for SliceMeans<'_, E> {
    type Out = Vec<(u32, f32)>;
    #[inline(always)]
    fn run<const BYTES: usize>(self) -> Self::Out {
        let SliceMeans { l, v, z } = self;
        let [w, h, d] = l.n;
        let mut out = Vec::new();
        let near = |c: usize, k: usize, e: usize| (c + k).saturating_sub(1).min(e - 1);
        for y in l.rows[z].clone() {
            let bits = &l.layer[(z * h + y) * l.words..][..l.words];
            let rows: [usize; 9] =
                std::array::from_fn(|k| (near(z, k / 3, d) * h + near(y, k % 3, h)) * w);
            for from in (0..w).step_by(SHELL) {
                let mut on = bits[from / 64] >> (from % 64) & ((1 << SHELL) - 1);
                if on == 0 {
                    continue;
                }
                let mut put = |k: usize, m: f32| {
                    let m = if m.is_nan() {
                        self.ordered(&rows, from + k)
                    } else {
                        m
                    };
                    out.push(((y * w + from + k) as u32, m));
                };
                // side by side where many voxels of the part are in the layer
                if on.count_ones() < 5 || from == 0 || from + SHELL >= w {
                    while on != 0 {
                        let k = on.trailing_zeros() as usize;
                        on &= on - 1;
                        if let Some(m) = self.one(&rows, from + k) {
                            put(k, m);
                        }
                    }
                    continue;
                }
                let mut sum = [0f32; SHELL];
                let mut count = [0i32; SHELL];
                for &row in &rows {
                    let at = row + from - 1;
                    let values: &[E::B; SHELL + 2] =
                        v[at..at + SHELL + 2].try_into().expect("a row's part");
                    let marks: &[u8; SHELL + 2] =
                        l.mark[at..at + SHELL + 2].try_into().expect("a row's part");
                    for dx in 0..3 {
                        for k in 0..SHELL {
                            let m = i32::from(marks[k + dx]);
                            sum[k] += f32::from_bits(
                                E::get(values[k + dx]).to_bits() & m.wrapping_neg() as u32,
                            );
                            count[k] += m;
                        }
                    }
                }
                while on != 0 {
                    let k = on.trailing_zeros() as usize;
                    on &= on - 1;
                    if count[k] > 0 {
                        put(k, sum[k] / count[k] as f32);
                    }
                }
            }
        }
        out
    }
}

/// The diagram's layers over a volume that holds the control points' values; `report` takes each layer's voxels with a value, those still
/// without one and those it visited.
fn grow<E: Elem>(
    v: &mut [E::B],
    n: [usize; 3],
    mark: Vec<u8>,
    mut left: usize,
    store: fn(f32) -> E::B,
    threads: usize,
    mut report: impl FnMut(usize, usize, usize),
) {
    let [w, h, d] = n;
    let (mut l, mut waiting) = Layers::new(n, mark, threads);
    loop {
        let visited = l.next(&waiting, threads);
        waiting = Vec::new();
        let new = {
            let (l, v) = (&l, &*v);
            map(threads, (0..d).collect(), |z| {
                wide::run(SliceMeans::<E> { l, v, z })
            })
        };
        // (a voxel that waited may have no marked neighbour: it has no value yet and does not count)
        let found: usize = new.iter().map(Vec::len).sum();
        each(
            threads,
            v.chunks_mut(w * h).zip(new).collect(),
            |(v, new): (&mut [E::B], Vec<(u32, f32)>)| {
                for (i, m) in new {
                    v[i as usize] = store(m);
                }
            },
        );
        left = left.saturating_sub(found);
        report(found, left, visited);
        if found == 0 || left == 0 {
            return;
        }
    }
}

/// Whole numbers of a volume of bytes, shorts or ints, or the bytes at each voxel's index in its row.
fn whole(m: &Mri, f: i32, as_bytes: bool) -> Vec<i32> {
    let [w, h, _] = extents(m);
    let v = frame(m, f);
    if as_bytes {
        let size = m.bytes_per_vox as usize;
        return (0..v.len() / size)
            .map(|i| i32::from(v[i / w * w * size + i % w]))
            .collect();
    }
    let _ = h;
    match m.kind {
        types::UCHAR => v.iter().map(|&b| b.into()).collect(),
        types::SHORT => v
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&b| i16::from_le_bytes(b).into())
            .collect(),
        types::USHRT => v
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&b| u16::from_le_bytes(b).into())
            .collect(),
        types::LONG => v
            .as_chunks::<8>()
            .0
            .iter()
            .map(|&b| i64::from_le_bytes(b) as i32)
            .collect(),
        types::FLOAT => v
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&b| f32::from_le_bytes(b) as i32)
            .collect(),
        _ => v
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&b| i32::from_le_bytes(b))
            .collect(),
    }
}

impl Process {
    /// Whether the two functions print their steps (`DIAG_SHOW` and `DIAG_VERBOSE`).
    fn bubble_shown(&self) -> bool {
        self.gdiag & (DIAG_SHOW | DIAG_VERBOSE) == DIAG_SHOW | DIAG_VERBOSE
    }

    /// FS-586 (both modes): a control or destination volume that does not hold the source's voxels.
    fn bubble_volumes(&mut self, v: &Vols, name: &str, frames: bool) -> Result<bool, Stop> {
        let (s, c, d) = (v.a(), v.b(), v.d());
        let n = extents(s);
        let holds = extents(c) == n
            && extents(d) == n
            && plain(c, 0)
            && (!frames || d.nframes >= s.nframes)
            && (0..d.nframes.min(s.nframes)).all(|f| plain(d, f));
        if !holds && !n.contains(&0) {
            self.note(&FS_586, format!("{name}: a control or destination volume that does not hold the source's voxels: refused (FreeSurfer reads and writes outside it)"));
            self.error_exit(
                codes::BAD_PARM,
                format!("{name}: the control and destination volumes must have the source's size")
                    .as_bytes(),
            )?;
        }
        Ok(holds)
    }

    /// `MRIbuildVoronoiDiagram(src, ctrl, dst)`: the control points' values, and every other voxel's from its layer.
    pub fn mri_voronoi_diagram(
        &mut self,
        src: &mut Mri,
        ctrl: &mut Mri,
        dst: Dst,
        threads: usize,
    ) -> Result<VolOut, Stop> {
        let kind = src.kind;
        let (name, store) = match kind {
            types::FLOAT => ("Float", Store::Float),
            types::SHORT => ("Short", Store::Round),
            types::UCHAR => ("Uchar", Store::Truncate),
            _ => {
                self.error_printf(
                    codes::UNSUPPORTED,
                    format!("MRIbuildVoronoiDiagram: src type {kind} unsupported").as_bytes(),
                );
                return Ok(VolOut::Nothing);
            }
        };
        let mut v = Vols::new(src, Some(ctrl), dst);
        if !v.has_dst() {
            if kind == types::SHORT {
                let reproduce = self.mode().reproduce();
                let how = if reproduce {
                    "refused (FreeSurfer crashes)"
                } else {
                    "a new volume"
                };
                self.note(
                    &FS_583,
                    format!("the Voronoi diagram of a 16-bit volume without a destination: {how}"),
                );
                if reproduce {
                    self.error_exit(
                        codes::BAD_PARM,
                        b"mriBuildVoronoiDiagramShort: no destination",
                    )?;
                    return Ok(VolOut::Nothing);
                }
            }
            let c = self.mri_clone_new(v.a())?;
            v.set_dst(c);
        }
        if v.d().kind != kind {
            self.error_exit(
                codes::UNSUPPORTED,
                format!("mriBuildVoronoiDiagram{name}: incorrect input type(s)").as_bytes(),
            )?;
            return Ok(VolOut::Nothing);
        }
        if ![types::UCHAR, types::INT].contains(&v.b().kind) {
            self.error_exit(
                codes::UNSUPPORTED,
                b"mriMarkUnmarkedNeighbors: all inputs must be MRI_UCHAR or MRI_INT",
            )?;
            return Ok(VolOut::Nothing);
        }
        let n = extents(v.a());
        if n.contains(&0)
            || !self.bubble_volumes(&v, "MRIbuildVoronoiDiagram", false)?
            || !plain(v.a(), 0)
        {
            return Ok(v.out());
        }
        let [w, h, d] = n;
        let slice = w * h;
        let shown = self.bubble_shown();
        let reproduce = self.mode().reproduce();
        // the 16-bit version reads the marks byte by byte
        let as_bytes = kind == types::SHORT && v.b().kind == types::INT && reproduce;
        if kind == types::SHORT && v.b().kind == types::INT {
            let how = if reproduce {
                "read byte by byte, as FreeSurfer's"
            } else {
                "read by value"
            };
            self.note(
                &FS_585,
                format!("an int control volume for a 16-bit Voronoi diagram: {how}"),
            );
        }
        // the control volume's marks, and whether each voxel is a control point (its value's low byte)
        let mark_of = |c: i32| match c {
            CONTROL_NONE => NONE,
            CONTROL_MARKED | CONTROL_NBR => NBR,
            CONTROL_TMP => TMP,
            _ => u8::MAX,
        };
        let ints = if v.b().kind == types::INT {
            whole(v.b(), 0, false)
        } else {
            Vec::new()
        };
        if kind == types::UCHAR {
            for c in ints.iter().filter(|&&c| c > 255) {
                self.put_out(format!("ctrl={c}\n").as_bytes());
            }
        }
        let mark: Vec<u8> = if ints.is_empty() {
            frame(v.b(), 0).iter().map(|&c| mark_of(c.into())).collect()
        } else {
            ints.iter().map(|&c| mark_of(c)).collect()
        };
        let left = mark.iter().filter(|&&m| m == NONE).count();
        let tmp: Vec<usize> = mark
            .iter()
            .enumerate()
            .filter(|(_, m)| **m == TMP)
            .map(|(i, _)| i)
            .collect();
        // the control points' values, 0 elsewhere, in the destination
        {
            let size = v.a().bytes_per_vox as usize;
            let in_place = v.d_is_a();
            let row = w * size;
            for y in 0..h * d {
                let at = y * w;
                if !in_place {
                    let (a, to) = v.a_and_d();
                    frame_mut(to, 0)[y * row..][..row]
                        .copy_from_slice(&frame(a, 0)[y * row..][..row]);
                }
                let out = &mut frame_mut(v.d_mut(), 0)[y * row..][..row];
                for (x, o) in out.chunks_exact_mut(size).enumerate() {
                    let control = if ints.is_empty() {
                        mark[at + x] != NONE
                    } else {
                        ints[at + x] as u8 != 0
                    };
                    if !control {
                        o.fill(0);
                    }
                }
            }
        }
        let mut lines = Vec::new();
        let gap = if store == Store::Round { "      " } else { "" };
        let mut report = |found: usize, left: usize, visited: usize| {
            if shown {
                lines.extend(format!("Voronoi: {found} voxels assigned, {left} remaining, {visited} visited.{gap}\n").into_bytes());
            }
        };
        let out = frame_mut(v.d_mut(), 0);
        if as_bytes {
            let mut value: Vec<f32> = I16::all(out).iter().map(|&b| I16::get(b)).collect();
            diagram_by_bytes(&mut value, &ints, n, &mut report);
            for (o, v) in I16::all_mut(out).iter_mut().zip(&value) {
                *o = (*v as i16).to_le_bytes();
            }
        } else {
            drop(ints);
            match store {
                Store::Float => grow::<F32>(
                    F32::all_mut(out),
                    n,
                    mark,
                    left,
                    f32::to_le_bytes,
                    threads,
                    report,
                ),
                Store::Round => {
                    grow::<I16>(I16::all_mut(out), n, mark, left, rounded, threads, report)
                }
                Store::Truncate => {
                    grow::<U8>(U8::all_mut(out), n, mark, left, truncated, threads, report)
                }
            }
        }
        if shown {
            lines.push(b'\n');
            self.put_err(&lines);
        }
        // the control volume's waiting marks taken back
        for i in tmp {
            self.mri_set_vox_val(
                v.vol_mut(1),
                (i % w) as i32,
                (i / w % h) as i32,
                (i / slice) as i32,
                0,
                0.0,
                0,
            )?;
        }
        Ok(v.out())
    }

    /// `MRIsoapBubble(src, ctrl, dst, niter, min_change)`: up to `niter` passes of means around the control points; the source may
    /// be its own destination.
    #[allow(clippy::too_many_arguments)]
    pub fn mri_soap_bubble(
        &mut self,
        src: &mut Mri,
        ctrl: &mut Mri,
        dst: Dst,
        niter: i32,
        min_change: f32,
        threads: usize,
    ) -> Result<VolOut, Stop> {
        let mut v = Vols::new(src, Some(ctrl), dst);
        if niter <= 0 {
            if v.d_is_a() {
                return Ok(v.out());
            }
            let made = !v.has_dst();
            if made {
                let Some(c) = self.mri_copy(v.a(), None)?.new_object() else {
                    return Ok(VolOut::Nothing);
                };
                v.set_dst(c);
            } else {
                let (a, d) = v.a_and_d();
                self.mri_copy(a, Some(d))?;
            }
            return Ok(v.out());
        }
        let kind = v.a().kind;
        if kind == types::FLOAT && v.b().kind != types::UCHAR {
            self.error_exit(
                codes::UNSUPPORTED,
                b"mriSoapBubbleFloat: ctrl must be UCHAR",
            )?;
            return Ok(VolOut::Nothing);
        }
        if !v.has_dst() {
            let Some(c) = self.mri_copy(v.a(), None)?.new_object() else {
                return Ok(VolOut::Nothing);
            };
            v.set_dst(c);
        }
        let n = extents(v.a());
        if n.contains(&0) || !self.bubble_volumes(&v, "MRIsoapBubble", true)? {
            return Ok(v.out());
        }
        let frames = v.a().nframes;
        if kind == types::FLOAT && v.d().kind == types::FLOAT {
            let mut b = Region::default();
            self.mri_bounding_box(v.b(), 0, &mut b)?;
            let mut bounds = Bounds::of(&b, 0);
            let mut most = 0f32;
            let shown = self.bubble_shown();
            for f in 0..frames {
                let (b_volume, d) = v.b_and_d();
                let (control, map) = (frame(b_volume, 0), F32::all_mut(frame_mut(d, f)));
                let passes = bubble_float(
                    map,
                    control,
                    n,
                    &b,
                    &mut bounds,
                    &mut most,
                    niter,
                    min_change,
                    // (a frame's last change is where the next one's begin)
                    shown || frames > 1,
                    threads,
                );
                if shown {
                    for (i, change) in passes.into_iter().enumerate() {
                        self.put_err(
                            format!("soap bubble iteration {} of {niter}\n", i + 1).as_bytes(),
                        );
                        let change = sprintf_f64(b"%f", f64::from(change));
                        self.put_out(
                            &[format!("iter {i}: max change ").as_bytes(), &change, b"\n"].concat(),
                        );
                    }
                }
            }
            return Ok(v.out());
        }
        self.bubble_whole(&mut v, niter)?;
        Ok(v.out())
    }

    /// The soap bubble of the other types, by FreeSurfer's passes over whole numbers.
    fn bubble_whole(&mut self, v: &mut Vols, niter: i32) -> Result<(), Stop> {
        let n = extents(v.a());
        let [w, h, d] = n;
        let kind = v.a().kind;
        let short = kind == types::SHORT;
        let reproduce = self.mode().reproduce();
        let wide_control = v.b().kind != types::UCHAR;
        let wide_voxels = !short && v.d().kind != types::UCHAR;
        if wide_control || wide_voxels {
            let how = if reproduce {
                "read byte by byte, as FreeSurfer's"
            } else {
                "read by value"
            };
            self.note(
                &FS_585,
                format!("a soap bubble's volume of a wider type: {how}"),
            );
        }
        let control: Vec<bool> = whole(v.b(), 0, wide_control && reproduce)
            .into_iter()
            .map(|c| c as u8 == MARKED)
            .collect();
        let near = |i: usize| {
            let (x, y, z) = (i % w, i / w % h, i / w / h);
            let at = move |c: usize, k: usize, e: usize| (c + k).saturating_sub(1).min(e - 1);
            (0..27).map(move |k| (at(z, k / 9, d) * h + at(y, k / 3 % 3, h)) * w + at(x, k % 3, w))
        };
        let round = |v: f64| if v < 0.0 { v - 0.5 } else { v + 0.5 } as i32;
        for f in 0..v.a().nframes {
            let bytes = wide_voxels && reproduce;
            let mut now = whole(v.d(), f, bytes);
            let mut work = now.clone();
            if short {
                for i in 0..now.len() {
                    if control[i] {
                        continue;
                    }
                    let (mut sum, mut n) = (0i32, 0);
                    for j in near(i).filter(|&j| control[j]) {
                        sum = sum.wrapping_add(now[j]);
                        n += 1;
                    }
                    if n > 0 {
                        now[i] = round(f64::from(sum as f32 / n as f32));
                    }
                }
            }
            for pass in 0..niter {
                if self.bubble_shown() {
                    self.put_err(
                        format!("soap bubble iteration {} of {niter}\n", pass + 1).as_bytes(),
                    );
                }
                for i in 0..now.len() {
                    if !control[i] {
                        let sum = near(i).fold(0f32, |s, j| s + now[j] as f32);
                        work[i] = round(f64::from(sum / 27.0));
                    }
                }
                now.copy_from_slice(&work);
            }
            for (i, &value) in now.iter().enumerate() {
                let (x, y, z) = (i % w, i / w % h, i / w / h);
                if bytes {
                    let size = v.d().bytes_per_vox as usize;
                    frame_mut(v.d_mut(), f)[(z * h + y) * w * size + x] = value as u8;
                } else {
                    self.mri_set_vox_val(
                        v.d_mut(),
                        x as i32,
                        y as i32,
                        z as i32,
                        f,
                        value as f32,
                        0,
                    )?;
                }
            }
        }
        Ok(())
    }
}

/// A mean as a 16-bit voxel: `nint`.
fn rounded(m: f32) -> [u8; 2] {
    I16::put(m, true).0
}

/// A mean as a byte: truncated.
fn truncated(m: f32) -> [u8; 1] {
    [double_to_int(f64::from(m), true).0 as u8]
}

/// The passes of the float soap bubble made together.
const TOGETHER: usize = 6;

/// One frame of the float soap bubble, and each pass's largest change; `box0` the control points' box, `bounds` and `most` carried from frame to frame.
#[allow(clippy::too_many_arguments)]
fn bubble_float(
    v: &mut [[u8; 4]],
    control: &[u8],
    n: [usize; 3],
    box0: &Region,
    bounds: &mut Bounds,
    most: &mut f32,
    niter: i32,
    min_change: f32,
    exact: bool,
    threads: usize,
) -> Vec<f32> {
    let [w, h, _] = n;
    let slice = w * h;
    // the copy made before anything else
    let mut work = v.to_vec();
    let near = |c: usize, k: usize, by: usize, e: usize| (c + k).saturating_sub(by).min(e - 1);
    // the means of the control points within two voxels
    let area = Bounds::of(box0, 2).within(n);
    let share = n[2].div_ceil(resolve_threads(threads)).max(1);
    let source = &work;
    let first = map(
        threads,
        v.chunks_mut(share * slice).enumerate().collect(),
        |(k, out): (usize, &mut [[u8; 4]])| {
            let mut most = 0f32;
            let mine = k * share..k * share + out.len() / slice;
            let (x0, x1) = (area[0].start, area[0].end);
            // the five slices around the present one
            let mut five: [(usize, Marked); 5] =
                std::array::from_fn(|_| (usize::MAX, Marked::new(w, h)));
            for z in area[2].start.max(mine.start)..area[2].end.min(mine.end) {
                let around: [usize; 5] = std::array::from_fn(|k| near(z, k, 2, n[2]));
                for &z in &around {
                    let (held, m) = &mut five[z % 5];
                    if *held != z {
                        let r = z * slice..(z + 1) * slice;
                        m.fill(&source[r.clone()], &control[r], w);
                        *held = z;
                    }
                }
                let marks = &control[z * slice..][..slice];
                for y in area[1].clone() {
                    let row = y * w + x0..y * w + x1;
                    let counts = around.map(|z| &five[z % 5].1.count[row.clone()]);
                    if counts.iter().all(|c| c.iter().all(|&c| c == 0)) {
                        continue;
                    }
                    let rows: [&[f32]; 25] = std::array::from_fn(|k| {
                        let at = near(y, k % 5, 2, h) * (w + 4);
                        &five[around[k / 5] % 5].1.values[at + x0..at + x1 + 4]
                    });
                    let line = &mut out[(z - mine.start) * slice..][row.clone()];
                    let d = wide::run(Mean125 {
                        rows: &rows,
                        counts: &counts,
                        control: &marks[row],
                        out: line,
                    });
                    most = if d > most { d } else { most };
                    for (x, o) in line.iter_mut().enumerate() {
                        let count: u8 = counts.iter().map(|c| c[x]).sum();
                        if !f32::from_le_bytes(*o).is_nan()
                            || marks[y * w + x0 + x] == MARKED
                            || count == 0
                        {
                            continue;
                        }
                        // in FreeSurfer's order, whose first NaN stays
                        let mut s = 0.0;
                        for i in 0..125 {
                            let at = near(y, i / 5 % 5, 2, h) * w + near(x0 + x, i % 5, 2, w);
                            let at = around[i / 25] * slice + at;
                            if control[at] == MARKED {
                                s = sse::add32(s, f32::from_le_bytes(source[at]));
                            }
                        }
                        *o = sse::div32(s, f32::from(count)).to_le_bytes();
                    }
                }
            }
            most
        },
    );
    for d in first {
        if d > *most {
            *most = d;
        }
    }
    let begin = bounds.within(n);
    let mut changes_of = Vec::new();
    // the first pass by itself: its changes are measured from the volume before the first means, the copy
    let mut all = Passes {
        n,
        control,
        exact: true,
    };
    let changes = {
        let from = &*v;
        let jobs = (work.chunks_mut(slice).enumerate())
            .filter(|(z, _)| begin[2].contains(z))
            .collect();
        map(threads, jobs, |(z, out): (usize, &mut [[u8; 4]])| {
            let old = out.to_vec();
            let of = |z: usize| &from[z * slice..][..slice];
            let s = SliceOf {
                around: [of(z.saturating_sub(1)), of(z), of((z + 1).min(n[2] - 1))],
                old: Some(&old),
                z,
                part: &begin,
            };
            all.slice(&s, out)
        })
    };
    let change = changes.into_iter().fold(Change::default(), Change::or);
    if change.most > *most {
        *most = change.most;
    }
    // what the first means wrote outside the pass's box is undone by FreeSurfer's copy of the work volume
    for z in area[2].clone() {
        for y in area[1].clone() {
            for x in area[0].clone() {
                if !(begin[0].contains(&x) && begin[1].contains(&y) && begin[2].contains(&z)) {
                    let i = z * slice + y * w + x;
                    v[i] = work[i];
                }
            }
        }
    }
    bounds.grow();
    changes_of.push(*most);
    let mut in_work = true;
    let mut done = 1;
    let ends = |most: f32| most < min_change;
    if ends(*most) {
        done = niter;
    } else {
        *most = 0.0;
    }
    // (a volume that changes little stops soon: few passes together at first)
    let mut together = if min_change > 0.0 { 2 } else { TOGETHER };
    while done < niter {
        let many = together.min((niter - done) as usize);
        together = (2 * together).min(TOGETHER);
        let (from, to): (&[[u8; 4]], &mut [[u8; 4]]) =
            if in_work { (&work, v) } else { (v, &mut work) };
        let mut parts = Vec::with_capacity(many);
        let mut b = Bounds { ..*bounds };
        for _ in 0..many {
            parts.push(b.within(n));
            b.grow();
        }
        all.exact = exact;
        let mut changes = all.run(from, to, &parts, threads);
        // (single precision leaves open which side of the limit a change is on)
        let open = |c: &Change| (c.most - min_change).abs() <= c.largest * f32::EPSILON * 2.0;
        if !exact && min_change > 0.0 && changes.iter().any(open) {
            all.exact = true;
            changes = all.run(from, to, &parts, threads);
        }
        let end = changes.iter().position(|c| ends(c.most));
        let made = end.map_or(many, |k| k + 1);
        if made < many {
            // the passes after the last one were not to be made
            to.copy_from_slice(from);
            all.run(from, to, &parts[..made], threads);
        }
        for c in &changes[..made] {
            bounds.grow();
            changes_of.push(c.most);
        }
        *most = end.map_or(0.0, |k| changes[k].most);
        in_work = !in_work;
        done = if end.is_some() {
            niter
        } else {
            done + made as i32
        };
    }
    if in_work {
        v.copy_from_slice(&work);
    }
    changes_of
}

/// The layers of a 16-bit diagram whose int marks are read as bytes (FS-585, `reproduce`): FreeSurfer's passes.
fn diagram_by_bytes(
    value: &mut [f32],
    control: &[i32],
    n: [usize; 3],
    report: &mut dyn FnMut(usize, usize, usize),
) {
    let [w, h, d] = n;
    let mut mark: Vec<i32> = control
        .iter()
        .map(|&c| if c == CONTROL_MARKED { CONTROL_NBR } else { c })
        .collect();
    let mut left = control.iter().filter(|&&c| c == CONTROL_NONE).count();
    let near = |i: usize| {
        let (x, y, z) = (i % w, i / w % h, i / w / h);
        let at = move |c: usize, k: usize, e: usize| (c + k).saturating_sub(1).min(e - 1);
        (0..27).map(move |k| (at(z, k / 9, d) * h + at(y, k / 3 % 3, h)) * w + at(x, k % 3, w))
    };
    loop {
        let (mut found, mut visited) = (0, 0);
        let old = mark.clone();
        for i in 0..mark.len() {
            if old[i] == CONTROL_NONE && near(i).any(|j| old[j] == CONTROL_NBR) {
                mark[i] = CONTROL_TMP;
            }
        }
        for m in &mut mark {
            *m = match *m {
                CONTROL_NBR => CONTROL_MARKED,
                CONTROL_TMP => CONTROL_NBR,
                other => other,
            };
        }
        // the byte at a voxel's index in its row of ints
        let byte = |i: usize| mark[i / w * w + i % w / 4].to_le_bytes()[i % w % 4];
        for i in 0..mark.len() {
            if byte(i) != NBR {
                continue;
            }
            visited += 1;
            let (mut sum, mut n) = (0f32, 0);
            for j in near(i).filter(|&j| byte(j) == MARKED) {
                sum += value[j];
                n += 1;
            }
            if n > 0 {
                value[i] = I16::get(rounded(sum / n as f32));
                found += 1;
            }
        }
        left = left.saturating_sub(found);
        report(found, left, visited);
        if found == 0 || left == 0 {
            return;
        }
    }
}
