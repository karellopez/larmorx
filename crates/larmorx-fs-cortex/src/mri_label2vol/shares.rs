// SPDX-License-Identifier: Apache-2.0
//! The part of each voxel that each label of a segmentation fills (`--new-aseg2vol`, `MRIseg2SegPVF`; spec §6.1).
//!
//! An output voxel is asked at a grid of points inside it, each point's label the segmentation's at the nearest voxel. A row of voxels is
//! asked for one point of the grid at a time: the places of a row are vectors, and the voxels all of whose points meet one label, which
//! are nearly all, are found by comparing rows; only the others are counted point by point. The segmentation is read as numbers of its
//! labels, two bytes a voxel.

use std::time::Instant;

use larmorx_core::defects::{FS_12, FS_1263, FS_1264, FS_1265, FS_1266, FS_1267};
use larmorx_core::wide::{self, Kernel};
use larmorx_fs_core::mri::lta::lta_type;
use larmorx_fs_core::mri::{ColorTable, Lta, Mri, types};
use larmorx_fs_core::volume::ltachain::LtaInto;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::threads::each;

use super::onto::Labels;
use crate::speech::{CRASHED, number, refuse, say, told};

/// The points of a voxel looked at together.
const BATCH: usize = 32;
/// The most a `float` that grows by 1 reaches.
const COUNTED: u64 = 1 << 24;

/// The points asked for in a voxel along one axis: how many, the first, the step.
#[derive(Clone, Copy, Debug)]
struct Steps {
    many: i32,
    first: f64,
    by: f64,
}

impl Steps {
    fn new(many: i32) -> Steps {
        let by = 1.0 / f64::from(many);
        Steps {
            many,
            first: -0.5 + by / 2.0,
            by,
        }
    }

    /// The `i`-th point of a voxel.
    #[inline(always)]
    fn at(self, voxel: usize, i: i32) -> f64 {
        (voxel as f64 + self.first) + self.by * f64::from(i)
    }
}

/// The segmentation as numbers of its labels: 0 for none, `k + 1` for the `k`-th.
enum Numbers {
    Few(Vec<u16>),
    Many(Vec<u32>),
}

/// A number of a label.
trait Number: Copy + Default + PartialEq + Send + Sync {
    fn of(n: u32) -> Self;
    fn get(self) -> u32;
}

impl Number for u16 {
    fn of(n: u32) -> u16 {
        n as u16
    }
    fn get(self) -> u32 {
        u32::from(self)
    }
}

impl Number for u32 {
    fn of(n: u32) -> u32 {
        n
    }
    fn get(self) -> u32 {
        self
    }
}

/// A coordinate to the nearest whole number as FreeSurfer's `nint` rounds.
#[inline(always)]
fn nint(x: f64) -> u32 {
    let half = if x < 0.0 { -0.5 } else { 0.5 };
    (x + half) as i32 as u32
}

/// A row of voxels at one of their points: the segmentation's voxels there.
struct Places<'a> {
    /// The rows of the matrix without the first column, already added up as FreeSurfer does, for this point.
    m: [[f64; 4]; 3],
    begin: i32,
    first: f64,
    more: f64,
    /// The point's other two coordinates.
    rest: [f64; 2],
    extent: [u32; 3],
    to: &'a mut [u32],
}

impl Kernel for Places<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let [w, h, d] = self.extent;
        let [y, z] = self.rest;
        for (i, to) in self.to.iter_mut().enumerate() {
            let x = (f64::from(self.begin + i as i32) + self.first) + self.more;
            let [a, b, c] = self
                .m
                .map(|m| nint((m[1] * y + (m[0] * x + m[3])) + m[2] * z));
            let n = a.wrapping_add(w.wrapping_mul(b.wrapping_add(h.wrapping_mul(c))));
            let inside = (a < w) & (b < h) & (c < d);
            *to = if inside { n } else { u32::MAX };
        }
    }
}

/// How a voxel's fractions become its label (§6.1.1).
struct Tissue<'a> {
    labels: &'a [i32],
    /// Each label's kind of tissue, from 0 on; none for a label that has none.
    kind: Vec<Option<usize>>,
    many: usize,
}

/// A voxel's label, and whether the kinds of tissue decided.
fn decided(t: &Tissue, counts: &[(u32, u64)], points: f32) -> (i32, bool) {
    let part = |n: u64| n.min(COUNTED) as f32 / points;
    if points == 0.0 && !t.labels.is_empty() {
        // (FS-1266: every part is 0 / 0, which nothing is above)
        return (t.labels[0], true);
    }
    let all = counts.iter().fold(0f32, |sum, c| sum + part(c.1));
    if all < 0.5 {
        return (0, false);
    }
    let first = t.labels.first().copied().unwrap_or(0);
    let mut best = (first, 0f32);
    for &(k, n) in counts {
        if part(n) > best.1 {
            best = (t.labels[k as usize], part(n));
        }
    }
    if best.1 >= 0.5 {
        return (best.0, false);
    }
    let mut of = [0f32; 16];
    for &(k, n) in counts {
        if let Some(kind) = t.kind[k as usize] {
            of[kind] += part(n);
        }
    }
    let mut kind = 0;
    let mut most = 0f32;
    for (k, &v) in of[..t.many].iter().enumerate() {
        if v > most {
            (kind, most) = (k, v);
        }
    }
    let mut best = (first, 0f32);
    for &(k, n) in counts {
        if t.kind[k as usize] == Some(kind) && part(n) > best.1 {
            best = (t.labels[k as usize], part(n));
        }
    }
    (best.0, true)
}

/// Where the segmentation has labels: the least and the greatest place along each axis.
type Box3 = [[f64; 2]; 3];

/// The parts, asked for on every voxel.
struct Ask<'a, T> {
    seg: &'a [T],
    extent: [u32; 3],
    m: [[f64; 4]; 3],
    steps: [Steps; 3],
    /// The output's row length and rows.
    row: usize,
    rows: usize,
    points: f32,
    tissue: Option<&'a Tissue<'a>>,
    filled: Box3,
}

/// One slice of the output: its frames, and what is told of it.
struct Slice<'a> {
    slice: usize,
    frames: Vec<&'a mut [[u8; 4]]>,
    hits: u64,
    decided: bool,
}

impl<T: Number> Ask<'_, T> {
    /// The voxels of a row whose points may meet a label.
    fn piece(&self, r: usize, s: usize) -> std::ops::Range<usize> {
        let (mut a, mut b) = (0.0, self.row as f64);
        for (m, [least, most]) in self.m.iter().zip(self.filled) {
            let from = m[3] + m[1] * r as f64 + m[2] * s as f64;
            // (half a voxel of the output around its middle, half of one of the segmentation, and room for rounding)
            let around = 0.5 * (m[0].abs() + m[1].abs() + m[2].abs()) + 0.6;
            let ends = [least - around - from, most + around - from];
            if m[0].abs() < 1e-6 {
                // (it hardly moves along the row)
                let moves = 1e-6 * self.row as f64;
                if ends[0] > moves || ends[1] < -moves {
                    return 0..0;
                }
                continue;
            }
            let [x, y] = ends.map(|e| e / m[0]);
            a = f64::max(a, x.min(y) - 1.0);
            b = f64::min(b, x.max(y) + 2.0);
        }
        let (a, b) = (a.max(0.0) as usize, b.max(0.0) as usize);
        a..b.max(a)
    }

    fn slice(&self, to: &mut Slice) {
        let w = self.row;
        let mut places = vec![0u32; w];
        let mut met = vec![T::default(); w * BATCH];
        let mut same = vec![true; w];
        // each voxel's labels and their points
        let mut all: Vec<Vec<(u32, u64)>> = vec![Vec::new(); w];
        let [a, b, c] = self.steps;
        for r in 0..self.rows {
            // (without a point every voxel is the first label's: FS-1266)
            let piece = if self.points == 0.0 {
                0..w
            } else {
                self.piece(r, to.slice)
            };
            if piece.is_empty() {
                continue;
            }
            let begin = piece.start;
            let w = piece.len();
            let place = &mut places[..w];
            let same = &mut same[..w];
            let counts = &mut all[..w];
            counts.iter_mut().for_each(Vec::clear);
            let mut k = 0;
            for i in 0..a.many {
                for j in 0..b.many {
                    for l in 0..c.many {
                        wide::run(Places {
                            m: self.m,
                            begin: begin as i32,
                            first: a.first,
                            more: a.by * f64::from(i),
                            rest: [b.at(r, j), c.at(to.slice, l)],
                            extent: self.extent,
                            to: &mut *place,
                        });
                        let (before, row) = met.split_at_mut(k * w);
                        let row = &mut row[..w];
                        for (v, &at) in row.iter_mut().zip(&*place) {
                            *v = self.seg.get(at as usize).copied().unwrap_or_default();
                        }
                        if k > 0 {
                            for ((s, a), b) in same.iter_mut().zip(&*row).zip(&*before) {
                                *s &= a == b;
                            }
                        }
                        k += 1;
                        if k == BATCH {
                            add(counts, &met, same, k);
                            k = 0;
                        }
                    }
                }
            }
            if k > 0 {
                add(counts, &met, same, k);
            }
            for (x, counts) in counts.iter_mut().enumerate() {
                to.hits += counts.iter().map(|c| c.1).sum::<u64>();
                counts.sort_unstable();
                let at = r * self.row + begin + x;
                if let Some(t) = self.tissue {
                    let (label, by_tissue) = decided(t, counts, self.points);
                    to.decided |= by_tissue;
                    to.frames[0][at] = label.to_le_bytes();
                } else {
                    for &(k, n) in &*counts {
                        let part = n.min(COUNTED) as f32 / self.points;
                        to.frames[k as usize][at] = part.to_le_bytes();
                    }
                }
            }
        }
    }
}

/// Adds the labels that a row's voxels met at `k` points to their counts.
fn add<T: Number>(counts: &mut [Vec<(u32, u64)>], met: &[T], same: &mut [bool], k: usize) {
    let w = counts.len();
    let one = |to: &mut Vec<(u32, u64)>, n: u32, by: u64| {
        if n == 0 {
            return;
        }
        match to.iter_mut().find(|c| c.0 == n - 1) {
            Some(c) => c.1 += by,
            None => to.push((n - 1, by)),
        }
    };
    for (x, to) in counts.iter_mut().enumerate() {
        if same[x] {
            one(to, met[x].get(), k as u64);
        } else {
            for i in 0..k {
                one(to, met[i * w + x].get(), 1);
            }
            same[x] = true;
        }
    }
}

/// The segmentation's labels but 0, sorted, and its voxels as their numbers.
fn numbered(p: &mut Process, seg: &Mri, threads: usize) -> Result<(Vec<i32>, Numbers), Stop> {
    let n = seg.vox_per_vol as usize;
    let voxels = Labels::of(seg).ok_or(Stop::Exit(1))?;
    // (FS-12: what no `int` holds)
    let reproduce = p.mode().reproduce();
    let whole = move |v: f32| {
        if (-2_147_483_648.0..2_147_483_648.0).contains(&v) {
            v as i32
        } else if reproduce {
            i32::MIN
        } else {
            v as i32
        }
    };
    let (labels, beyond) = voxels.distinct(n, threads, whole);
    if beyond {
        let what = if reproduce {
            "gave -2147483648"
        } else {
            "saturated"
        };
        p.note(
            &FS_12,
            format!("a segmentation's label beyond the int range {what}"),
        );
    }
    let labels: Vec<i32> = labels.into_iter().filter(|&l| l != 0).collect();
    if labels.first().is_some_and(|&l| l < 0) {
        // (FreeSurfer: a place before its memory's first)
        p.note(&FS_1263, "a label below 0 has a frame of its own");
    }
    let made = if labels.len() < usize::from(u16::MAX) {
        Numbers::Few(numbers(&voxels, n, &labels, whole, threads))
    } else {
        Numbers::Many(numbers(&voxels, n, &labels, whole, threads))
    };
    Ok((labels, made))
}

/// Where the segmentation has labels.
fn filled<T: Number>(v: &[T], extent: [u32; 3], threads: usize) -> Box3 {
    let [w, h, _] = extent.map(|n| n as usize);
    // (a slice's: the least and the greatest column and row, and whether it has any)
    let mut slices = vec![([usize::MAX, 0, usize::MAX, 0], false); v.len() / (w * h).max(1)];
    let jobs = v.chunks((w * h).max(1)).zip(&mut slices).collect();
    each(threads, jobs, |(v, (ends, any)): (&[T], &mut _)| {
        for (r, row) in v.chunks(w).enumerate() {
            let Some(first) = row.iter().position(|&n| n != T::default()) else {
                continue;
            };
            let last = row.iter().rposition(|&n| n != T::default());
            *ends = [
                ends[0].min(first),
                ends[1].max(last.unwrap_or(first)),
                ends[2].min(r),
                r,
            ];
            *any = true;
        }
    });
    let mut to = [[f64::INFINITY, f64::NEG_INFINITY]; 3];
    for (s, (ends, _)) in slices.iter().enumerate().filter(|(_, s)| s.1) {
        for (to, ends) in to
            .iter_mut()
            .zip([[ends[0], ends[1]], [ends[2], ends[3]], [s, s]])
        {
            *to = [to[0].min(ends[0] as f64), to[1].max(ends[1] as f64)];
        }
    }
    to
}

fn numbers<T: Number>(
    voxels: &Labels,
    n: usize,
    labels: &[i32],
    whole: impl Fn(f32) -> i32 + Sync,
    threads: usize,
) -> Vec<T> {
    let mut to = vec![T::default(); n];
    let jobs = larmorx_fs_surf::threads::pieces(&mut to, 1 << 18);
    each(threads, jobs, |(first, to)| {
        let mut some = [0f32; 512];
        let mut last = (0f32, T::default());
        for (k, to) in to.chunks_mut(some.len()).enumerate() {
            let few = &mut some[..to.len()];
            voxels.row(first + 512 * k, few);
            for (to, &v) in to.iter_mut().zip(&*few) {
                if v != last.0 {
                    let number = labels.binary_search(&whole(v)).map_or(0, |k| k as u32 + 1);
                    last = (v, T::of(number));
                }
                *to = last.1;
            }
        }
    });
    to
}

/// How many points along one side of a voxel (`round`, then an `int`).
fn many(p: &mut Process, size: f64, by: f64) -> Result<i32, Stop> {
    let n = (size / by).round();
    if n.is_nan() {
        return Ok(i32::MIN);
    }
    if n.abs() < 2_147_483_648.0 {
        return Ok(n as i32);
    }
    too_many(p, by, &[&number(n), b" points along a voxel's side"])?;
    Ok(i32::MIN)
}

/// FS-1267.
fn too_many(p: &mut Process, size: f64, what: &[&[u8]]) -> Result<(), Stop> {
    if told(p, &FS_1267, "a count that wrapped", "an error") {
        return Ok(());
    }
    let head: [&[u8]; 3] = [
        b"ERROR: MRIseg2SegPVF(): resmm ",
        &number(size),
        b" asks for ",
    ];
    Err(refuse(p, &[&head[..], what].concat()))
}

/// `MRIseg2SegPVF(seg, lta, size, table)`: the parts of the labels, a frame each, or with a table of tissues the labels.
pub(super) fn shared(
    p: &mut Process,
    seg: &Mri,
    lta: &mut Lta,
    tissue: Option<&ColorTable>,
    size: f64,
    factor: i32,
    threads: usize,
) -> Result<Mri, Stop> {
    let begun = Instant::now();
    let mut size = if size == 0.0 {
        f64::from(seg.geom.xsize / factor as f32)
    } else {
        size
    };
    let (labels, numbers) = numbered(p, seg, threads)?;
    if p.lta_mri_is_source(lta, seg)? != 0 {
        p.lta_invert(lta, LtaInto::Itself)?;
    }
    p.lta_change_type(lta, lta_type::LINEAR_VOX_TO_VOX)?;
    let first = lta.xforms.first().ok_or(Stop::Exit(1))?;
    let (g, m) = (first.src.clone(), first.m_l.clone().ok_or(Stop::Exit(1))?);
    let voxel = [g.xsize, g.ysize, g.zsize];
    if size == 0.0 {
        let own = &seg.geom;
        let least = |a: f32, b: f32| if a < b { a } else { b };
        size = f64::from(least(least(own.xsize, own.ysize), own.zsize));
    }
    let mut counts = [1; 3];
    if size > 0.0 {
        for (n, v) in counts.iter_mut().zip(voxel) {
            *n = many(p, f64::from(v), size)?.max(1);
        }
    } else {
        let n = many(p, size.abs(), 1.0)?;
        counts = [n; 3];
        let beyond = size.abs() >= 2_147_483_648.0;
        if n < 1 && !beyond && !told(p, &FS_1266, "no point asked for", "one point a voxel") {
            counts = [1; 3];
        }
    }
    let product = counts.iter().map(|&n| i128::from(n)).product::<i128>();
    if counts[0] > 0 && product > i128::from(i32::MAX) {
        let text = format!("{product} points a voxel");
        too_many(p, size, &[text.as_bytes()])?;
    }
    let points = counts[0].wrapping_mul(counts[1]).wrapping_mul(counts[2]) as f32;
    let steps = counts.map(Steps::new);
    let (w, h, d) = (g.width, g.height, g.depth);
    let voxels = i64::from(w) * i64::from(h) * i64::from(d);
    let team = threads;
    let text = format!(
        "MRIseg2SegPVF(): Initilizing cache nsegs = {}, nvox = {voxels}, nthreads={team}, DoSeg={}",
        labels.len(),
        i32::from(tissue.is_some())
    );
    say(p, &[text.as_bytes()]);
    let mut line = [b"resmm=".to_vec(), number(size)].concat();
    for (k, name) in ["c", "r", "s"].iter().enumerate() {
        let comma = if k == 0 { "" } else { "," };
        line.extend_from_slice(format!("{comma} {name}: ").as_bytes());
        let s = steps[k];
        let numbers = [
            number(f64::from(voxel[k])),
            s.many.to_string().into_bytes(),
            number(s.first),
            number(s.by),
        ];
        line.extend_from_slice(&numbers.join(&b' '));
    }
    let each_step = |k: usize| number(f64::from(voxel[k] / counts[k] as f32));
    let deltas = [each_step(0), each_step(1), each_step(2)].join(&b' ');
    let more: [&[u8]; 5] = [
        &line,
        b"\ndelta ",
        &deltas,
        b", npervox = ",
        &number(f64::from(points)),
    ];
    say(p, &more);
    // (FreeSurfer's program writes out here what it has said: a crash after it leaves these lines)
    p.flush();
    if p.gdiag_no > 0 {
        say(p, &more);
        let seconds = number(begun.elapsed().as_secs_f64());
        let end = format!(", nvox={voxels}");
        say(
            p,
            &[
                b"MRIseg2SegPVF(): starting fill t = ",
                &seconds,
                end.as_bytes(),
            ],
        );
    }
    let (kind, frames) = match tissue {
        Some(_) => (types::INT, 1),
        None => (types::FLOAT, labels.len() as i32),
    };
    let mut out = super::thin(p, [w, h, d], kind, frames)?;
    p.use_vol_geom(&g, &mut out)?;
    p.copy_pulse_parameters(seg, &mut out);

    let known = tissue.map(|t| kinds(&labels, t));
    let rows = [1, 2, 3].map(|r| [1, 2, 3, 4].map(|c| f64::from(m.at(r, c))));
    let grid = [&seg.geom.width, &seg.geom.height, &seg.geom.depth].map(|&n| n as u32);
    let (row, rows_of) = (w.max(0) as usize, h.max(0) as usize);
    let plane = row * rows_of;
    let mut slices: Vec<Slice> = (0..d.max(0) as usize)
        .map(|slice| Slice {
            slice,
            frames: Vec::with_capacity(frames as usize),
            hits: 0,
            decided: false,
        })
        .collect();
    if let Some(v) = out.voxels.as_mut().filter(|_| frames > 0) {
        let v = v.as_chunks_mut::<4>().0;
        for frame in v.chunks_mut((plane * slices.len()).max(1)) {
            for (piece, to) in frame.chunks_mut(plane).zip(&mut slices) {
                to.frames.push(piece);
            }
        }
    }
    if frames > 0 {
        let known = known.as_ref().map(|k| &k.0);
        let filled = match &numbers {
            Numbers::Few(v) => filled(v, grid, threads),
            Numbers::Many(v) => filled(v, grid, threads),
        };
        let jobs = slices.iter_mut().collect();
        macro_rules! ask {
            ($seg:expr) => {{
                let ask = Ask {
                    seg: $seg,
                    extent: grid,
                    m: rows,
                    steps,
                    row,
                    rows: rows_of,
                    points,
                    tissue: known,
                    filled,
                };
                each(threads, jobs, |s: &mut Slice| ask.slice(s));
            }};
        }
        match &numbers {
            Numbers::Few(v) => ask!(v),
            Numbers::Many(v) => ask!(v),
        }
    }
    let hits = slices.iter().map(|s| s.hits).sum::<u64>() as i32;
    let voted = slices.iter().any(|s| s.decided);
    drop(slices);
    if let Some((_, lacking, without)) = known.filter(|_| voted) {
        if let Some(l) = lacking {
            if told(p, &FS_1264, "FreeSurfer's crash", "an error") {
                return Err(CRASHED);
            }
            let text = format!(
                "ERROR: MRIseg2SegPVF(): the segmentation's label {l} is not in the colour table"
            );
            return Err(refuse(p, &[text.as_bytes()]));
        }
        if without {
            p.note(&FS_1265, "a label without a kind of tissue does not vote");
        }
    }
    let seconds = number(begun.elapsed().as_secs_f64());
    let end = format!(", nhits={hits}, nthreads={team}");
    say(
        p,
        &[b"MRIseg2SegPVF(): done t = ", &seconds, end.as_bytes()],
    );
    Ok(out)
}

/// The labels' kinds of tissue, the first label that the table lacks, whether a label has no kind.
fn kinds<'a>(labels: &'a [i32], table: &ColorTable) -> (Tissue<'a>, Option<i32>, bool) {
    let many = table.tissue.as_ref().map_or(1, |t| t.entries.len());
    let many = many.saturating_sub(1).min(16);
    let entry = |l: i32| {
        let at = usize::try_from(l).ok()?;
        table.entries.get(at)?.as_ref()
    };
    let lacking = labels.iter().copied().find(|&l| entry(l).is_none());
    let kind: Vec<Option<usize>> = labels
        .iter()
        .map(|&l| {
            let t = usize::try_from(entry(l)?.tissue_type - 1).ok()?;
            (t < many).then_some(t)
        })
        .collect();
    let without = kind.contains(&None);
    (Tissue { labels, kind, many }, lacking, without)
}
