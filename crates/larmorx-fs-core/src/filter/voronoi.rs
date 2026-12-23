// SPDX-License-Identifier: Apache-2.0
//! The Voronoi diagram of the control points and the soap bubble (`specs/freesurfer-filter.md` §24):
//! `MRIbuildVoronoiDiagram`, `MRIsoapBubble`.
//!
//! The diagram grows in layers. FreeSurfer passes four times over the volume for each; here a layer is the list of
//! its voxels, slice by slice, and each voxel is reached once. The soap bubble's pass is a mean of 27
//! voxels whose sum, in single precision, keeps its order: the sums of a row's voxels run side by side. Its two volumes
//! change places after a pass instead of one being copied into the other.

use larmorx_core::defects::{FS_583, FS_585, FS_586};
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

/// `out[x] += rows[..][x + dx]` for the 3 (or 5) columns `dx` of each row in turn, then the mean over 27: a row of the soap
/// bubble's pass.
struct Mean27<'a> {
    /// The nine rows, a column before and one after the voxels included.
    rows: &'a [&'a [[u8; 4]]; 9],
    /// The voxels' values now, and whether each is a control point.
    old: &'a [[u8; 4]],
    control: &'a [u8],
    out: &'a mut [[u8; 4]],
}

impl Kernel for Mean27<'_> {
    /// The largest change.
    type Out = f32;
    #[inline(always)]
    fn run<const BYTES: usize>(self) -> f32 {
        const T: usize = 32;
        let w = self.out.len();
        let mut most = 0f32;
        let mut x = 0;
        while x < w {
            let n = T.min(w - x);
            let mut sum = [0f32; T];
            for r in self.rows {
                for dx in 0..3 {
                    for (s, v) in sum[..n].iter_mut().zip(&r[x + dx..x + dx + n]) {
                        *s += f32::from_le_bytes(*v);
                    }
                }
            }
            let (old, c, out) = (
                &self.old[x..x + n],
                &self.control[x..x + n],
                &mut self.out[x..x + n],
            );
            let mut change = [0f32; T];
            for i in 0..n {
                let was = f32::from_le_bytes(old[i]);
                let on = c[i] == MARKED;
                let new = sum[i] / 27.0;
                let d = (f64::from(sum[i]) / 27.0 - f64::from(was)).abs() as f32;
                out[i] = if on { was } else { new }.to_le_bytes();
                change[i] = if on { 0.0 } else { d };
            }
            for d in change {
                most = if d > most { d } else { most };
            }
            x += n;
        }
        most
    }
}

/// The sums and counts of the control points of a row's 5 x 5 x 5 neighbourhoods.
struct Near5<'a> {
    /// The 25 rows' values and marks, two columns before and two after the voxels included.
    rows: &'a [(&'a [[u8; 4]], &'a [u8])],
    sum: &'a mut [f32],
    count: &'a mut [f32],
}

impl Kernel for Near5<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        const T: usize = 32;
        let w = self.sum.len();
        let mut x = 0;
        while x < w {
            let n = T.min(w - x);
            let (mut sum, mut count) = ([0f32; T], [0i32; T]);
            for (v, c) in self.rows {
                let (v, c) = (&v[x..x + n + 4], &c[x..x + n + 4]);
                if !c.contains(&MARKED) {
                    continue;
                }
                for dx in 0..5 {
                    for i in 0..n {
                        let on = i32::from(c[i + dx] == MARKED);
                        // (a term of +0 changes no sum that began at +0)
                        sum[i] += f32::from_bits(
                            u32::from_le_bytes(v[i + dx]) & on.wrapping_neg() as u32,
                        );
                        count[i] += on;
                    }
                }
            }
            self.sum[x..x + n].copy_from_slice(&sum[..n]);
            for (o, c) in self.count[x..x + n].iter_mut().zip(count) {
                *o = c as f32;
            }
            x += n;
        }
    }
}

/// The box a pass works in, grown a voxel a pass: first and one past the last voxel along each axis. (Without a control point FreeSurfer's box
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

/// Columns `from..to` of a row with `by` more on each side, the edge voxel standing for one past the row.
fn wider<T: Copy>(row: &[T], from: usize, to: usize, by: usize, out: &mut Vec<T>) {
    out.clear();
    for x in from as i64 - by as i64..(to + by) as i64 {
        out.push(row[x.clamp(0, row.len() as i64 - 1) as usize]);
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
                    threads,
                );
                if self.bubble_shown() {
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
    threads: usize,
) -> Vec<f32> {
    let [w, h, _] = n;
    let slice = w * h;
    // the copy made before anything else
    let mut work = v.to_vec();
    let near = |c: usize, k: usize, by: usize, e: usize| (c + k).saturating_sub(by).min(e - 1);
    // the means of the control points within two voxels
    let area = Bounds::of(box0, 2).within(n);
    let first = map(
        threads,
        v.chunks_mut(slice)
            .enumerate()
            .filter(|(z, _)| area[2].contains(z))
            .collect(),
        |(z, out): (usize, &mut [[u8; 4]])| {
            let mut most = 0f32;
            let (x0, x1) = (area[0].start, area[0].end);
            let m = x1 - x0;
            let (mut sum, mut count) = (vec![0f32; m], vec![0f32; m]);
            let mut wide_rows: Vec<(Vec<[u8; 4]>, Vec<u8>)> = vec![Default::default(); 25];
            let inside = x0 >= 2 && x1 + 2 <= w;
            let mut at = [0; 25];
            for y in area[1].clone() {
                let mut any = false;
                for (k, (values, marks)) in wide_rows.iter_mut().enumerate() {
                    let row = (near(z, k / 5, 2, n[2]) * h + near(y, k % 5, 2, h)) * w;
                    at[k] = row;
                    if inside {
                        any |= control[row + x0 - 2..row + x1 + 2].contains(&MARKED);
                        continue;
                    }
                    wider(&control[row..row + w], x0, x1, 2, marks);
                    wider(&work[row..row + w], x0, x1, 2, values);
                    any |= marks.contains(&MARKED);
                }
                if !any {
                    continue;
                }
                let rows: [(&[[u8; 4]], &[u8]); 25] = std::array::from_fn(|k| {
                    if inside {
                        let r = at[k] + x0 - 2..at[k] + x1 + 2;
                        (&work[r.clone()], &control[r])
                    } else {
                        (&wide_rows[k].0[..], &wide_rows[k].1[..])
                    }
                });
                wide::run(Near5 {
                    rows: &rows,
                    sum: &mut sum,
                    count: &mut count,
                });
                for x in x0..x1 {
                    let i = y * w + x;
                    if control[z * slice + i] == MARKED || count[x - x0] == 0.0 {
                        continue;
                    }
                    let mut mean = sum[x - x0] / count[x - x0];
                    if mean.is_nan() {
                        let terms = rows
                            .iter()
                            .flat_map(|(v, c)| (0..5).map(move |k| (v[x - x0 + k], c[x - x0 + k])));
                        let s = terms
                            .filter(|t| t.1 == MARKED)
                            .fold(0.0, |s, t| sse::add32(s, f32::from_le_bytes(t.0)));
                        mean = sse::div32(s, count[x - x0]);
                    }
                    let d = (mean - f32::from_le_bytes(out[i])).abs();
                    if d > most {
                        most = d;
                    }
                    out[i] = mean.to_le_bytes();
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
    let mut in_work = false;
    let mut changes_of = Vec::new();
    for pass in 0..niter {
        let (from, to): (&mut [[u8; 4]], &mut [[u8; 4]]) = if in_work {
            (&mut work, v)
        } else {
            (v, &mut work)
        };
        let b = bounds.within(n);
        let old_from_work = pass == 0;
        let changes = {
            let from = &*from;
            map(
                threads,
                to.chunks_mut(slice)
                    .enumerate()
                    .filter(|(z, _)| b[2].contains(z))
                    .collect(),
                |(z, out): (usize, &mut [[u8; 4]])| {
                    let (x0, x1) = (b[0].start, b[0].end);
                    let mut rows: [Vec<[u8; 4]>; 9] = Default::default();
                    let mut most = 0f32;
                    let mut before = Vec::new();
                    for y in b[1].clone() {
                        // the nine rows with a column more on each side: the volume's own where they lie inside it
                        let at: [usize; 9] = std::array::from_fn(|k| {
                            (near(z, k / 3, 1, n[2]) * h + near(y, k % 3, 1, h)) * w
                        });
                        let inside = x0 > 0 && x1 < w;
                        if !inside {
                            for (r, at) in rows.iter_mut().zip(at) {
                                wider(&from[at..at + w], x0, x1, 1, r);
                            }
                        }
                        let refs: [&[[u8; 4]]; 9] = std::array::from_fn(|k| {
                            if inside {
                                &from[at[k] + x0 - 1..at[k] + x1 + 1]
                            } else {
                                &rows[k][..]
                            }
                        });
                        let i = z * slice + y * w;
                        // the work copy is older than the first means
                        let old = if old_from_work {
                            before.clear();
                            before.extend_from_slice(&out[y * w + x0..y * w + x1]);
                            &before[..]
                        } else {
                            &from[i + x0..i + x1]
                        };
                        let line = &mut out[y * w + x0..y * w + x1];
                        let d = wide::run(Mean27 {
                            rows: &refs,
                            old,
                            control: &control[i + x0..i + x1],
                            out: line,
                        });
                        for (x, o) in line.iter_mut().enumerate() {
                            if f32::from_le_bytes(*o).is_nan() && control[i + x0 + x] != MARKED {
                                let s = refs
                                    .iter()
                                    .flat_map(|r| (0..3).map(move |k| r[x + k]))
                                    .fold(0.0, |s, v| sse::add32(s, f32::from_le_bytes(v)));
                                *o = sse::div32(s, 27.0).to_le_bytes();
                            }
                        }
                        most = if d > most { d } else { most };
                    }
                    most
                },
            )
        };
        for d in changes {
            if d > *most {
                *most = d;
            }
        }
        if pass == 0 {
            // what the first means wrote outside the pass's box is undone by FreeSurfer's copy of the work volume
            for z in area[2].clone() {
                for y in area[1].clone() {
                    for x in area[0].clone() {
                        if !(begin[0].contains(&x)
                            && begin[1].contains(&y)
                            && begin[2].contains(&z))
                        {
                            let i = z * slice + y * w + x;
                            from[i] = to[i];
                        }
                    }
                }
            }
        }
        in_work = !in_work;
        bounds.grow();
        changes_of.push(*most);
        if *most < min_change {
            break;
        }
        *most = 0.0;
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
