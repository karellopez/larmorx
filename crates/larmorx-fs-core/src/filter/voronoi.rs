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

use super::{Elem, F32, each, extents, frame, frame_mut, map, plain};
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
        let w = self.sum.len();
        for (v, c) in self.rows {
            for dx in 0..5 {
                let (v, c) = (&v[dx..dx + w], &c[dx..dx + w]);
                for i in 0..w {
                    let on = c[i] == MARKED;
                    // (a term of +0 changes no sum that began at +0)
                    self.sum[i] += if on { f32::from_le_bytes(v[i]) } else { 0.0 };
                    self.count[i] += if on { 1.0 } else { 0.0 };
                }
            }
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

/// The layers of the diagram. A row of voxels is a row of bits in three sets: without a mark, in the layer, and (as bytes, which the means
/// read side by side) marked.
struct Layers {
    n: [usize; 3],
    /// Words a row (one more than its bits need).
    words: usize,
    none: Vec<u64>,
    layer: Vec<u64>,
    marked: Vec<u8>,
    /// The first and the end row of each slice that the layer reaches.
    rows: Vec<std::ops::Range<usize>>,
}

/// One slice of the next layer.
struct Reached {
    bits: Vec<u64>,
    rows: std::ops::Range<usize>,
}

impl Layers {
    fn new(n: [usize; 3], mark: &[u8]) -> Layers {
        let [w, h, d] = n;
        let words = w / 64 + 1;
        let mut l = Layers {
            n,
            words,
            none: vec![0; words * h * d],
            layer: vec![0; words * h * d],
            marked: vec![0; mark.len()],
            rows: vec![h..0; d],
        };
        for (row, m) in mark.chunks(w).enumerate() {
            for (x, &m) in m.iter().enumerate() {
                let bit = 1u64 << (x % 64);
                match m {
                    NONE => l.none[row * words + x / 64] |= bit,
                    NBR => {
                        l.layer[row * words + x / 64] |= bit;
                        let r = &mut l.rows[row / h];
                        *r = r.start.min(row % h)..r.end.max(row % h + 1);
                    }
                    MARKED => l.marked[row * w + x] = 1,
                    _ => {}
                }
            }
        }
        l
    }

    /// The voxels without a mark that touch the layer in slice `z`, and those that wait there (`waiting`, bits as the rows').
    fn reached(&self, z: usize, waiting: &[u64]) -> Reached {
        let [_, h, d] = self.n;
        let words = self.words;
        let near = z.saturating_sub(1)..(z + 2).min(d);
        let (mut lo, mut hi) = (h, 0);
        for r in &self.rows[near.clone()] {
            if !r.is_empty() {
                lo = lo.min(r.start.saturating_sub(1));
                hi = hi.max((r.end + 1).min(h));
            }
        }
        let mut out = Reached { bits: vec![0; words * h], rows: h..0 };
        let slice = words * h;
        for y in 0..h {
            let mut any = 0;
            let inside = y >= lo && y < hi;
            for k in 0..words {
                let mut bits = waiting.get(y * words + k).copied().unwrap_or(0);
                if inside {
                    let mut o = [0u64; 3];
                    for zz in near.clone() {
                        for yy in y.saturating_sub(1)..(y + 2).min(h) {
                            let at = zz * slice + yy * words + k;
                            o[1] |= self.layer[at];
                            if k > 0 {
                                o[0] |= self.layer[at - 1];
                            }
                            if k + 1 < words {
                                o[2] |= self.layer[at + 1];
                            }
                        }
                    }
                    let touched = o[1] | o[1] << 1 | o[1] >> 1 | o[0] >> 63 | o[2] << 63;
                    bits |= touched & self.none[z * slice + y * words + k];
                }
                out.bits[y * words + k] = bits;
                any |= bits;
            }
            if any != 0 {
                out.rows = out.rows.start.min(y)..y + 1;
            }
        }
        out
    }

    /// The next layer, with the voxels that wait in it (empty: none do); how many voxels it has.
    fn next(&mut self, waiting: &[u64], threads: usize) -> usize {
        let [w, h, d] = self.n;
        let slice = self.words * h;
        let new = map(threads, (0..d).collect(), |z| self.reached(z, waiting.get(z * slice..(z + 1) * slice).unwrap_or(&[])));
        let words = self.words;
        let jobs: Vec<_> = self
            .none
            .chunks_mut(slice)
            .zip(self.layer.chunks_mut(slice))
            .zip(self.marked.chunks_mut(w * h).zip(self.rows.iter_mut()))
            .zip(new)
            .collect();
        map(threads, jobs, |(((none, layer), (marked, rows)), new)| {
            let mut n = 0;
            // the layer becomes marked, the voxels reached the layer
            for y in rows.clone() {
                for (k, word) in layer[y * words..][..words].iter_mut().enumerate() {
                    let mut bits = std::mem::take(word);
                    while bits != 0 {
                        marked[y * w + k * 64 + bits.trailing_zeros() as usize] = MARKED;
                        bits &= bits - 1;
                    }
                }
            }
            for y in new.rows.clone() {
                for k in y * words..(y + 1) * words {
                    layer[k] = new.bits[k];
                    none[k] &= !new.bits[k];
                    n += new.bits[k].count_ones() as usize;
                }
            }
            *rows = new.rows;
            n
        })
        .into_iter()
        .sum()
    }

    /// The mean of the marked neighbours of voxel `(x, y, z)`, the nearest voxel standing for one past an edge.
    fn mean(&self, v: &[f32], [x, y, z]: [usize; 3]) -> f32 {
        let [w, h, d] = self.n;
        let (mut sum, mut n) = (0f32, 0i32);
        let near = |c: usize, k: usize, e: usize| (c + k).saturating_sub(1).min(e - 1);
        for dz in 0..3 {
            for dy in 0..3 {
                let row = (near(z, dz, d) * h + near(y, dy, h)) * w;
                for dx in 0..3 {
                    let i = row + near(x, dx, w);
                    if self.marked[i] == MARKED {
                        sum = sse::add32(sum, v[i]);
                        n += 1;
                    }
                }
            }
        }
        sse::div32(sum, n as f32)
    }
}

/// The means of the layer's voxels of slice `z` that have a marked neighbour: each one's place in the slice and its mean.
struct SliceMeans<'a> {
    l: &'a Layers,
    v: &'a [f32],
    z: usize,
}

/// The voxels of a row whose sums run side by side.
const SHELL: usize = 16;

impl Kernel for SliceMeans<'_> {
    type Out = Vec<(u32, f32)>;
    #[inline(always)]
    fn run<const BYTES: usize>(self) -> Self::Out {
        let SliceMeans { l, v, z } = self;
        let [w, h, d] = l.n;
        let mut out = Vec::new();
        let near = |c: usize, k: usize, e: usize| (c + k).saturating_sub(1).min(e - 1);
        for y in l.rows[z].clone() {
            let bits = &l.layer[(z * h + y) * l.words..][..l.words];
            let rows: [usize; 9] = std::array::from_fn(|k| (near(z, k / 3, d) * h + near(y, k % 3, h)) * w);
            for from in (0..w).step_by(SHELL) {
                let mut on = bits[from / 64] >> (from % 64) & ((1 << SHELL) - 1);
                if on == 0 {
                    continue;
                }
                let mut sum = [0f32; SHELL];
                let mut count = [0i32; SHELL];
                let inside = from > 0 && from + SHELL < w;
                for &row in &rows {
                    let (mut pv, mut pm) = ([0f32; SHELL + 2], [0u8; SHELL + 2]);
                    let (values, marks): (&[f32; SHELL + 2], &[u8; SHELL + 2]) = if inside {
                        let at = row + from - 1;
                        (
                            v[at..at + SHELL + 2].try_into().expect("a row's part"),
                            l.marked[at..at + SHELL + 2].try_into().expect("a row's part"),
                        )
                    } else {
                        for k in 0..SHELL + 2 {
                            let i = row + near(from, k, w);
                            (pv[k], pm[k]) = (v[i], l.marked[i]);
                        }
                        (&pv, &pm)
                    };
                    for dx in 0..3 {
                        for k in 0..SHELL {
                            let m = i32::from(marks[k + dx]);
                            // (a term of +0 changes no sum that began at +0)
                            sum[k] += f32::from_bits(values[k + dx].to_bits() & m.wrapping_neg() as u32);
                            count[k] += m;
                        }
                    }
                }
                while on != 0 {
                    let k = on.trailing_zeros() as usize;
                    on &= on - 1;
                    if count[k] == 0 {
                        continue;
                    }
                    let mut m = sum[k] / count[k] as f32;
                    if m.is_nan() {
                        m = l.mean(v, [from + k, y, z]);
                    }
                    out.push(((y * w + from + k) as u32, m));
                }
            }
        }
        out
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
        let control = whole(v.b(), 0, false);
        if kind == types::UCHAR {
            for c in control.iter().filter(|&&c| c > 255) {
                self.put_out(format!("ctrl={c}\n").as_bytes());
            }
        }
        // the control points' values, 0 elsewhere
        let source = self.frame_values(v.a())?;
        let mut value: Vec<f32> = source
            .into_iter()
            .zip(&control)
            .map(|(v, &c)| if c as u8 != 0 { v } else { 0.0 })
            .collect();
        let mark: Vec<u8> = control
            .iter()
            .map(|&c| match c {
                CONTROL_NONE => NONE,
                CONTROL_MARKED => NBR,
                CONTROL_TMP => TMP,
                CONTROL_NBR => NBR,
                _ => u8::MAX,
            })
            .collect();
        if as_bytes {
            self.diagram_by_bytes(&mut value, &control, n, store);
        } else {
            let mut left = control.iter().filter(|&&c| c == CONTROL_NONE).count();
            let mut l = Layers::new(n, &mark);
            let mut waiting = Vec::new();
            if mark.contains(&TMP) {
                waiting = vec![0u64; l.words * h * d];
                for (i, _) in mark.iter().enumerate().filter(|(_, m)| **m == TMP) {
                    waiting[i / w * l.words + i % w / 64] |= 1 << (i % w % 64);
                }
            }
            drop(mark);
            loop {
                let visited = l.next(&waiting, threads);
                waiting = Vec::new();
                let new = map(threads, (0..d).collect(), |z| wide::run(SliceMeans { l: &l, v: &value, z }));
                // (a voxel that waited may have no marked neighbour: it has no value yet and does not count)
                let found: usize = new.iter().map(Vec::len).sum();
                each(threads, value.chunks_mut(slice).zip(new).collect(), |(value, new): (&mut [f32], Vec<(u32, f32)>)| {
                    for (i, m) in new {
                        value[i as usize] = stored(m, store);
                    }
                });
                left = left.saturating_sub(found);
                if shown {
                    let gap = if store == Store::Round { "      " } else { "" };
                    self.put_err(format!("Voronoi: {found} voxels assigned, {left} remaining, {visited} visited.{gap}\n").as_bytes());
                }
                if found == 0 || left == 0 {
                    break;
                }
            }
        }
        if shown {
            self.put_err(b"\n");
        }
        // the destination, and the control volume's waiting marks taken back
        let out = frame_mut(v.d_mut(), 0);
        match store {
            Store::Float => {
                for (o, v) in F32::all_mut(out).iter_mut().zip(&value) {
                    *o = v.to_le_bytes();
                }
            }
            Store::Round => {
                for (o, v) in out.as_chunks_mut::<2>().0.iter_mut().zip(&value) {
                    *o = (*v as i32 as i16).to_le_bytes();
                }
            }
            Store::Truncate => {
                for (o, v) in out.iter_mut().zip(&value) {
                    *o = *v as i32 as u8;
                }
            }
        }
        if control.contains(&CONTROL_TMP) {
            let c = v.vol_mut(1);
            for (i, &k) in control.iter().enumerate() {
                if k == CONTROL_TMP {
                    self.mri_set_vox_val(
                        c,
                        (i % w) as i32,
                        (i / w % h) as i32,
                        (i / slice) as i32,
                        0,
                        0.0,
                        0,
                    )?;
                }
            }
        }
        Ok(v.out())
    }

    /// The layers of a 16-bit diagram whose int marks are read as bytes (FS-585, `reproduce`): FreeSurfer's passes.
    fn diagram_by_bytes(
        &mut self,
        value: &mut [f32],
        control: &[i32],
        n: [usize; 3],
        store: Store,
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
            let mut changed = 0;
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
                let (mut sum, mut n) = (0f32, 0);
                for j in near(i) {
                    if byte(j) == MARKED {
                        sum += value[j];
                        n += 1;
                    }
                }
                if n > 0 {
                    value[i] = stored(sum / n as f32, store);
                    changed += 1;
                }
            }
            left = left.saturating_sub(changed);
            if changed == 0 || left == 0 {
                return;
            }
        }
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
            let control = frame(v.b(), 0).to_vec();
            let mut bounds = Bounds::of(&b, 0);
            let mut most = 0f32;
            for f in 0..frames {
                let map = F32::all_mut(frame_mut(v.d_mut(), f));
                let passes = bubble_float(
                    map,
                    &control,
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

/// A mean as the diagram's type holds it.
fn stored(m: f32, store: Store) -> f32 {
    match store {
        Store::Float => m,
        Store::Round => {
            let v = f64::from(m);
            (double_to_int(if v < 0.0 { v - 0.5 } else { v + 0.5 }, true).0 as i16).into()
        }
        Store::Truncate => (double_to_int(f64::from(m), true).0 as u8).into(),
    }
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
            for y in area[1].clone() {
                let mut any = false;
                for (k, (values, marks)) in wide_rows.iter_mut().enumerate() {
                    let row = (near(z, k / 5, 2, n[2]) * h + near(y, k % 5, 2, h)) * w;
                    wider(&control[row..row + w], x0, x1, 2, marks);
                    wider(&work[row..row + w], x0, x1, 2, values);
                    any |= marks.contains(&MARKED);
                }
                if !any {
                    continue;
                }
                sum.fill(0.0);
                count.fill(0.0);
                let rows: Vec<(&[[u8; 4]], &[u8])> =
                    wide_rows.iter().map(|(v, c)| (&v[..], &c[..])).collect();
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
                        let at: [usize; 9] = std::array::from_fn(|k| (near(z, k / 3, 1, n[2]) * h + near(y, k % 3, 1, h)) * w);
                        let inside = x0 > 0 && x1 < w;
                        if !inside {
                            for (r, at) in rows.iter_mut().zip(at) {
                                wider(&from[at..at + w], x0, x1, 1, r);
                            }
                        }
                        let refs: [&[[u8; 4]]; 9] =
                            std::array::from_fn(|k| if inside { &from[at[k] + x0 - 1..at[k] + x1 + 1] } else { &rows[k][..] });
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
