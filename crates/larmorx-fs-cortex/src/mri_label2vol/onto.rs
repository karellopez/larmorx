// SPDX-License-Identifier: Apache-2.0
//! A segmentation onto another grid by the most voxels (`MRIaseg2volMU`, `specs/freesurfer-volume.md` §55).
//!
//! FreeSurfer makes a list of every voxel of the segmentation with its place in the output, sorts it and reads each output voxel's
//! labels from it. Nearly every output voxel meets one label only: so here the output itself keeps the first label a voxel meets and how
//! often, and only what differs from it goes to a list, which stays short. The output is shared out in slabs of slices: of each row of
//! the segmentation a slab takes the piece that falls in it, so no two threads write the same voxel and no list has to be put in order
//! but the short ones.
//!
//! What seldom happens (a colour table that lacks a label, a matrix that is no number) goes to the library's own function.

use larmorx_core::defects::FS_510;
use larmorx_core::wide::{self, Kernel};
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::lta::lta_type;
use larmorx_fs_core::mri::{ColorTable, Lta, Mri, types};
use larmorx_fs_core::volume::ltachain::LtaInto;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::threads::each;
use larmorx_fs_volumes::transform::apart;

/// A volume's extent.
type Extent = [usize; 3];
/// A 4 x 4 matrix, row by row.
pub(super) type Rows = [[f32; 4]; 4];

/// The number of a voxel outside.
const OUTSIDE: u32 = u32::MAX;

/// The voxels of a row of points, each a step along the first axis from the last: their numbers in the volume, the greatest number for
/// one outside.
pub(super) struct Row<'a> {
    /// The matrix, the first three of its rows used; its elements are numbers.
    pub m: &'a Rows,
    pub first: usize,
    /// The row, the slice and the fourth coordinate.
    pub rest: [f32; 3],
    pub extent: [u32; 3],
    pub to: &'a mut [u32],
}

/// A coordinate rounded half away from zero (what an `int` does not hold is outside any grid).
#[inline(always)]
fn rounded(x: f32) -> u32 {
    let whole = x as i32;
    let part = x - whole as f32;
    let up = i32::from(part >= 0.5) - i32::from(part <= -0.5);
    whole.wrapping_add(up) as u32
}

impl Row<'_> {
    #[inline(always)]
    fn at(m: &[f32; 4], x: f32, rest: [f32; 3]) -> f32 {
        x * m[0] + rest[0] * m[1] + rest[1] * m[2] + rest[2] * m[3]
    }
}

impl Kernel for Row<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let [w, h, d] = self.extent;
        let first = self.first as u32;
        for (i, to) in self.to.iter_mut().enumerate() {
            let x = (first + i as u32) as i32 as f32;
            let [a, b, c] = [0, 1, 2].map(|k| rounded(Row::at(&self.m[k], x, self.rest)));
            let n = a.wrapping_add(w.wrapping_mul(b.wrapping_add(h.wrapping_mul(c))));
            let inside = (a < w) & (b < h) & (c < d);
            *to = if inside { n } else { OUTSIDE };
        }
    }
}

/// The voxels' values as labels: the `float` FreeSurfer reads, cut to an `int`.
#[derive(Clone, Copy)]
pub(super) struct Labels<'a> {
    kind: i32,
    bytes: &'a [u8],
}

/// A `float` as an `int` as x86-64 cuts it.
#[inline(always)]
fn cut(v: f32) -> i32 {
    // (below the range the nearest `int` is the least)
    if v < 2_147_483_648.0 {
        v as i32
    } else {
        i32::MIN
    }
}

/// A row of values as labels.
struct Cut<'a> {
    from: &'a [f32],
    to: &'a mut [i32],
}

impl Kernel for Cut<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        for (to, &v) in self.to.iter_mut().zip(self.from) {
            *to = cut(v);
        }
    }
}

impl<'a> Labels<'a> {
    /// The first frame's; none for a type that holds no single numbers.
    pub fn of(m: &'a Mri) -> Option<Labels<'a>> {
        let known = [
            types::UCHAR,
            types::SHORT,
            types::USHRT,
            types::INT,
            types::LONG,
            types::FLOAT,
        ];
        let bytes = m.voxels.as_deref()?;
        known.contains(&m.kind).then_some(Labels {
            kind: m.kind,
            bytes,
        })
    }

    /// `each` of the voxels from `first` on, a row's.
    #[inline]
    pub fn row(&self, first: usize, to: &mut [f32]) {
        let n = to.len();
        macro_rules! read {
            ($t:ty) => {{
                const N: usize = size_of::<$t>();
                let from = self.bytes[first * N..(first + n) * N].as_chunks::<N>().0;
                for (to, b) in to.iter_mut().zip(from) {
                    *to = <$t>::from_le_bytes(*b) as f32;
                }
            }};
        }
        match self.kind {
            types::UCHAR => read!(u8),
            types::SHORT => read!(i16),
            types::USHRT => read!(u16),
            types::INT => read!(i32),
            types::LONG => read!(i64),
            _ => read!(f32),
        }
    }

    /// Which of the first `n` voxels hold one of these labels.
    pub fn any_of(&self, n: usize, labels: [i32; 2], threads: usize) -> Vec<bool> {
        let mut to = vec![false; n];
        let jobs = larmorx_fs_surf::threads::pieces(&mut to, 1 << 18);
        each(threads, jobs, |(first, to)| {
            let mut some = [0f32; 512];
            for (k, to) in to.chunks_mut(some.len()).enumerate() {
                let few = &mut some[..to.len()];
                self.row(first + 512 * k, few);
                for (to, &v) in to.iter_mut().zip(&*few) {
                    let l = cut(v);
                    *to = (l == labels[0]) | (l == labels[1]);
                }
            }
        });
        to
    }

    /// The labels there are, sorted, and whether a value was beyond what an `int` holds; `cut` makes a value a label.
    pub fn distinct(
        &self,
        n: usize,
        threads: usize,
        cut: impl Fn(f32) -> i32 + Sync,
    ) -> (Vec<i32>, bool) {
        const PIECE: usize = 1 << 18;
        let mut parts: Vec<(Vec<i32>, bool)> = vec![Default::default(); n.div_ceil(PIECE)];
        each(
            threads,
            parts.iter_mut().enumerate().collect(),
            |(k, (to, beyond))| {
                let mut some = [0f32; 512];
                let (first, end) = (k * PIECE, ((k + 1) * PIECE).min(n));
                let mut last = f32::NAN;
                for at in (first..end).step_by(some.len()) {
                    let few = &mut some[..(end - at).min(512)];
                    self.row(at, few);
                    for &v in &*few {
                        if v != last {
                            last = v;
                            *beyond |= !(-2_147_483_648.0..2_147_483_648.0).contains(&v);
                            let l = cut(v);
                            if let Err(place) = to.binary_search(&l) {
                                to.insert(place, l);
                            }
                        }
                    }
                }
            },
        );
        let beyond = parts.iter().any(|p| p.1);
        let mut all: Vec<i32> = parts.into_iter().flat_map(|p| p.0).collect();
        all.sort_unstable();
        all.dedup();
        (all, beyond)
    }
}

/// The matrices of the way: from the segmentation's voxels to the output's, and back.
struct Ways {
    there: Rows,
    back: Rows,
}

/// A matrix whose sums stay numbers.
pub(super) fn rows(m: &Matrix) -> Option<Rows> {
    let r: Rows =
        std::array::from_fn(|i| std::array::from_fn(|k| m.at(i as i32 + 1, k as i32 + 1)));
    // (beyond this a sum may be none)
    r.iter().flatten().all(|v| v.abs() < 1e30).then_some(r)
}

fn new(m: Returned<Matrix>) -> Option<Matrix> {
    match m {
        Returned::New(m) => Some(m),
        _ => None,
    }
}

/// The matrices as `MRIaseg2vol` makes them; none where one is not there or not a number.
fn ways(p: &mut Process, seg: &Mri, r: Option<&Matrix>, to: &Mri) -> Result<Option<Ways>, Stop> {
    let own = p.vox2ras_tkreg(&seg.geom)?;
    let ras = p.vox2ras_tkreg(&to.geom)?;
    let voxels = new(p.matrix_inverse(Some(&ras), None)?);
    let (Some(voxels), Some(r)) = (voxels, r) else {
        return Ok(None);
    };
    let half = new(p.matrix_multiply(Some(&voxels), Some(r), None)?);
    let there = new(p.matrix_multiply(half.as_ref(), Some(&own), None)?);
    let back = new(p.matrix_inverse(there.as_ref(), None)?);
    let pair = there
        .as_ref()
        .and_then(rows)
        .zip(back.as_ref().and_then(rows));
    Ok(pair.map(|(there, back)| Ways { there, back }))
}

/// The kinds of tissue of the labels there are, in the labels' order.
struct Kinds {
    labels: Vec<i32>,
    kind: Vec<i32>,
    /// How many kinds are compared.
    many: usize,
}

impl Kinds {
    fn of(&self, label: i32) -> i32 {
        self.labels
            .binary_search(&label)
            .map_or(-1, |k| self.kind[k])
    }
}

/// The kinds of the labels; none where the library has something to say about one.
fn kinds(labels: Vec<i32>, table: &ColorTable) -> Option<Kinds> {
    let many = table.tissue.as_ref()?.entries.len();
    let kind: Option<Vec<i32>> = labels
        .iter()
        .map(|&l| {
            let e = table.entries.get(usize::try_from(l).ok()?)?.as_ref()?;
            let t = e.tissue_type;
            (t != -2 && t < 100).then_some(t)
        })
        .collect();
    let few = (1..=100).contains(&many) && labels.len() <= 1000;
    kind.filter(|_| few)
        .map(|kind| Kinds { labels, kind, many })
}

/// What a slab's voxels meet beside their first label.
type More = Vec<(u32, i32, u32)>;

/// The voxels of one slab of the output.
struct Slab<'a> {
    first: usize,
    label: &'a mut [[u8; 4]],
    hits: &'a mut [[u8; 4]],
    /// Whether FreeSurfer's vote and the corrected one differ somewhere.
    differs: &'a mut bool,
}

/// The map of one segmentation.
struct Map<'a> {
    seg: Labels<'a>,
    from: Extent,
    to: Extent,
    ways: Ways,
    threshold: f64,
    kinds: Option<Kinds>,
    reproduce: bool,
}

fn extent(m: &Mri) -> Extent {
    let g = &m.geom;
    [g.width, g.height, g.depth].map(|n| n.max(0) as usize)
}

impl Map<'_> {
    /// The slice of the output that a voxel of the segmentation falls in.
    fn slice(&self, c: usize, r: usize, s: usize) -> i64 {
        let x = Row::at(&self.ways.there[2], c as f32, [r as f32, s as f32, 1.0]);
        x.round() as i64
    }

    /// The voxels of a row that fall in the slices `z`: a piece of it, as the slice only grows or only falls along a row.
    fn piece(&self, r: usize, s: usize, z: &std::ops::Range<i64>) -> std::ops::Range<usize> {
        let w = self.from[0];
        let ends = [self.slice(0, r, s), self.slice(w - 1, r, s)];
        if ends.iter().all(|e| z.contains(e)) {
            return 0..w;
        }
        if ends.iter().all(|&e| e < z.start) || ends.iter().all(|&e| e >= z.end) {
            return 0..0;
        }
        let grows = ends[0] <= ends[1];
        // (the first voxel for which something holds that then goes on holding)
        let from = |holds: &dyn Fn(i64) -> bool| {
            let (mut a, mut b) = (0, w);
            while a < b {
                let mid = a.midpoint(b);
                if holds(self.slice(mid, r, s)) {
                    b = mid;
                } else {
                    a = mid + 1;
                }
            }
            a
        };
        if grows {
            from(&|v| v >= z.start)..from(&|v| v >= z.end)
        } else {
            from(&|v| v < z.end)..from(&|v| v < z.start)
        }
    }

    /// One slab of the output.
    fn slab(&self, slab: Slab) {
        let Slab {
            first,
            label,
            hits,
            differs,
        } = slab;
        let plane = self.to[0] * self.to[1];
        let begin = (first * plane) as u32;
        let slices = label.len() / plane.max(1);
        let z = first as i64..(first + slices) as i64;
        let extent = self.to.map(|n| n as u32);
        let [w, h, d] = self.from;
        let mut voxel = vec![0u32; w.max(self.to[0])];
        let mut value = vec![0f32; w];
        let mut own = vec![0i32; w];
        let mut more: More = Vec::new();
        for s in 0..d {
            for r in 0..h {
                let piece = self.piece(r, s, &z);
                if piece.is_empty() {
                    continue;
                }
                let n = piece.len();
                let row = (r + h * s) * w;
                wide::run(Row {
                    m: &self.ways.there,
                    first: piece.start,
                    rest: [r as f32, s as f32, 1.0],
                    extent,
                    to: &mut voxel[..n],
                });
                self.seg.row(row + piece.start, &mut value[..n]);
                wide::run(Cut {
                    from: &value[..n],
                    to: &mut own[..n],
                });
                for (&at, &l) in voxel[..n].iter().zip(&own[..n]) {
                    let at = at.wrapping_sub(begin);
                    let there = hits.get_mut(at as usize).zip(label.get_mut(at as usize));
                    let Some((hit, first)) = there else {
                        continue;
                    };
                    let count = u32::from_ne_bytes(*hit);
                    if count == 0 {
                        *first = l.to_ne_bytes();
                    } else if *first != l.to_ne_bytes() {
                        match more.last_mut() {
                            Some(last) if (last.0, last.1) == (at, l) => last.2 += 1,
                            _ => more.push((at, l, 1)),
                        }
                        continue;
                    }
                    *hit = (count + 1).to_ne_bytes();
                }
            }
        }
        more.sort_unstable();
        let mut votes: Vec<(i32, u32)> = Vec::new();
        let mut rest = &more[..];
        while let Some(&(at, _, _)) = rest.first() {
            let end = rest.iter().take_while(|m| m.0 == at).count();
            let (own, after) = rest.split_at(end);
            rest = after;
            let k = at as usize;
            votes.clear();
            votes.push((i32::from_ne_bytes(label[k]), u32::from_ne_bytes(hits[k])));
            votes.extend(own.iter().map(|m| (m.1, m.2)));
            self.vote(&mut votes, differs, &mut label[k], &mut hits[k]);
        }
        // (no label has more than all of a voxel's hits)
        if 1.0 < self.threshold {
            for (l, n) in label.iter_mut().zip(&*hits) {
                if *n != [0; 4] {
                    *l = [0; 4];
                }
            }
        }
        self.filled(first, label, hits, &mut voxel, &mut value);
        // (a volume's bytes are little-endian)
        if cfg!(target_endian = "big") {
            label.iter_mut().chain(hits).for_each(|b| b.reverse());
        }
    }

    /// The label of a voxel that met several, and its count.
    fn vote(
        &self,
        votes: &mut Vec<(i32, u32)>,
        differs: &mut bool,
        label: &mut [u8; 4],
        hits: &mut [u8; 4],
    ) {
        votes.sort_unstable();
        votes.dedup_by(|b, a| {
            let same = a.0 == b.0;
            if same {
                a.1 += b.1;
            }
            same
        });
        let total: u32 = votes.iter().map(|v| v.1).sum();
        let mut best = votes[0];
        for &v in &votes[1..] {
            if v.1 > best.1 {
                best = v;
            }
        }
        if let Some(kinds) = &self.kinds {
            let below = |n: u32| (n as f32 / total as f32) < 0.5;
            let (winner, highest) = (below(best.1), below(votes[votes.len() - 1].1));
            *differs |= winner != highest;
            if if self.reproduce { highest } else { winner } {
                let mut of = [0u32; 100];
                for v in &*votes {
                    if let Ok(t) = usize::try_from(kinds.of(v.0)) {
                        of[t] += v.1;
                    }
                }
                let mut kind = 0;
                for t in 1..kinds.many {
                    if of[t] > of[kind] {
                        kind = t;
                    }
                }
                let mut pick: Option<(i32, u32)> = None;
                for &v in &*votes {
                    if kinds.of(v.0) == kind as i32 && pick.is_none_or(|p| v.1 >= p.1) {
                        pick = Some(v);
                    }
                }
                best = pick.unwrap_or((votes[0].0, 0));
            }
        }
        let share = f64::from(best.1) / f64::from(total);
        let written = if share < self.threshold { 0 } else { best.0 };
        *label = written.to_ne_bytes();
        *hits = best.1.to_ne_bytes();
    }

    /// The voxels that met no label: the segmentation's label at their own place.
    fn filled(
        &self,
        first: usize,
        label: &mut [[u8; 4]],
        hits: &mut [[u8; 4]],
        voxel: &mut [u32],
        value: &mut [f32],
    ) {
        let [w, h, _] = self.to;
        // (the fourth coordinate FreeSurfer has left from the last voxel it mapped)
        let last = self.from.map(|n| (n - 1) as f32);
        let fourth = Row::at(&self.ways.there[3], last[0], [last[1], last[2], 1.0]);
        let from = self.from.map(|n| n as u32);
        for (k, (label, hits)) in label.chunks_mut(w).zip(hits.chunks_mut(w)).enumerate() {
            // (all of them looked at: many at a time)
            if !hits.iter().fold(false, |any, n| any | (*n == [0; 4])) {
                continue;
            }
            wide::run(Row {
                m: &self.ways.back,
                first: 0,
                rest: [(k % h) as f32, (first + k / h) as f32, fourth],
                extent: from,
                to: &mut voxel[..w],
            });
            for ((l, n), &at) in label.iter_mut().zip(hits).zip(&*voxel) {
                if *n != [0; 4] {
                    continue;
                }
                *l = [0; 4];
                if at != OUTSIDE {
                    self.seg.row(at as usize, &mut value[..1]);
                    *l = cut(value[0]).to_ne_bytes();
                    *n = 1u32.to_ne_bytes();
                }
            }
        }
    }
}

/// `MRIaseg2volMU(seg, lta, threshold, factor, table)`: the labels and their counts; none after the library's message.
pub(super) fn onto(
    p: &mut Process,
    seg: &mut Mri,
    lta: &mut Lta,
    threshold: f64,
    factor: i32,
    table: Option<&ColorTable>,
    threads: usize,
) -> Result<Option<(Mri, Mri)>, Stop> {
    let at_source = p.lta_mri_is_source(lta, seg)? != 0;
    if !at_source || p.gdiag_no > 0 || lta.xforms.len() != 1 {
        return p.mri_aseg2vol_mu(seg, lta, threshold, factor, table);
    }
    // the way back, and the segmentation cut out and made finer
    let mut fine = None;
    let mut way = if factor == -1 {
        // (FreeSurfer's copy forgets the matrix' type, FS-195, which nothing here asks for)
        lta.clone()
    } else {
        let Some((cut, mut to_cut)) = p.mri_mask_and_upsample(seg, None, factor, 2, false)? else {
            return Ok(None);
        };
        let mut back = copied(p.lta_invert(&mut to_cut, LtaInto::New)?)?;
        let Some(both) = p.lta_concat2(&mut back, lta, true)? else {
            return Ok(None);
        };
        fine = Some(cut);
        both
    };
    let used: &Mri = fine.as_ref().unwrap_or(&*seg);
    if p.lta_mri_is_source(&way, used)? != 0 {
        p.lta_invert(&mut way, LtaInto::Itself)?;
    }
    p.lta_change_type(&mut way, lta_type::REGISTER_DAT)?;
    let r = way.xforms.first().and_then(|x| x.m_l.clone());
    let g = if p.lta_mri_is_source(lta, seg)? != 0 {
        lta.xforms[0].dst.clone()
    } else {
        lta.xforms[0].src.clone()
    };
    let mut head = p.mri_alloc_header(g.width, g.height, g.depth, types::INT, 1)?;
    p.use_vol_geom(&g, &mut head)?;
    p.copy_pulse_parameters(used, &mut head);

    let (from, to) = (extent(used), extent(&head));
    let fits = |e: Extent| e.iter().product::<usize>() < OUTSIDE as usize && !e.contains(&0);
    let known = table.is_none_or(|t| t.tissue.is_some());
    let map = if fits(from) && fits(to) && known {
        // (its messages, if there are any, are the library's to say)
        let (found, out, err) = apart(p, |q| ways(q, used, r.as_ref(), &head));
        let quiet = out.is_empty() && err.is_empty();
        let found = found.ok().flatten().filter(|_| quiet);
        Labels::of(used).zip(found).and_then(|(labels, ways)| {
            let kinds = match table {
                None => None,
                Some(t) => {
                    let n = from.iter().product();
                    Some(kinds(labels.distinct(n, threads, cut).0, t)?)
                }
            };
            Some(Map {
                seg: labels,
                from,
                to,
                ways,
                threshold,
                kinds,
                reproduce: p.mode().reproduce(),
            })
        })
    } else {
        None
    };
    let Some(map) = map else {
        return p.mri_aseg2vol(used, r.as_ref(), &head, threshold, table);
    };
    let mut grids = Vec::new();
    for _ in 0..2 {
        let g = &head.geom;
        let mut m = p.mri_alloc_sequence(g.width, g.height, g.depth, types::INT, 1)?;
        p.mri_copy_header(&head, Some(&mut m))?;
        grids.push(m);
    }
    let (hits, labels) = grids.pop().zip(grids.pop()).ok_or(Stop::Exit(1))?;
    let (mut labels, mut hits) = (labels, hits);
    let slabs = if threads > 1 { 4 * threads } else { 1 };
    let slices = to[2].div_ceil(slabs);
    let plane = to[0] * to[1];
    let mut differs = vec![false; to[2].div_ceil(slices)];
    if let (Some(l), Some(n)) = (labels.voxels.as_mut(), hits.voxels.as_mut()) {
        let l = l.as_chunks_mut::<4>().0.chunks_mut(slices * plane);
        let n = n.as_chunks_mut::<4>().0.chunks_mut(slices * plane);
        let jobs = l.zip(n).zip(&mut differs).enumerate();
        let jobs = jobs.map(|(k, ((label, hits), differs))| Slab {
            first: k * slices,
            label,
            hits,
            differs,
        });
        each(threads, jobs.collect(), |slab| map.slab(slab));
    }
    if differs.contains(&true) {
        let what = if map.reproduce {
            "the clear winner decided from the highest label's hits (FreeSurfer's)"
        } else {
            "the clear winner decided from the winning label's hits (FreeSurfer tests the highest label's)"
        };
        p.note(&FS_510, format!("MRIaseg2vol: {what}"));
    }
    Ok(Some((labels, hits)))
}

fn copied(l: Returned<Lta>) -> Result<Lta, Stop> {
    match l {
        Returned::New(l) => Ok(l),
        _ => Err(Stop::Exit(1)),
    }
}
