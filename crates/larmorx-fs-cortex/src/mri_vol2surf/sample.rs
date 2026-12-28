// SPDX-License-Identifier: Apache-2.0
//! The volume's values at the vertices' points (spec §3), every frame of them.
//!
//! A series has a few hundred frames, a vertex a handful of points: the frames are the long side. So the places of all points are found
//! once; the voxels they touch are gathered into a table in which a voxel's frames lie side by side (a cortex touches a third of a
//! brain's voxels, a volume is mostly air); then a vertex's points are the weighted sums of eight rows of that table, sixteen frames at
//! a time, and the volume, whose frames lie apart, is read once from end to end. A single frame needs no table.

use larmorx_core::wide::{self, Kernel};
use larmorx_fs_core::mri::types;
use larmorx_fs_core::sse::{add32, add64, mul64, narrow, widen};
use larmorx_fs_surf::Columns;
use larmorx_fs_surf::threads::each;

/// The vertices of a job.
const BLOCK: usize = 2048;
/// The vertices whose frames are made side by side before they go to their places.
const FEW: usize = 32;
/// The frames computed at a time.
const LANES: usize = 16;
/// No voxel.
const NONE: usize = usize::MAX;

/// How a coordinate becomes a voxel's number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Rounding {
    /// The nearest, halves away from 0.
    Round,
    Floor,
    /// The old tkregister's: down, up, down.
    Tkregister,
}

/// The four numbers of a 4 x 4 matrix's first three rows.
pub(crate) type Rows = [[f32; 4]; 3];

/// A volume's voxels.
#[derive(Clone, Copy)]
pub(crate) struct Voxels<'a> {
    pub extent: [usize; 3],
    pub frames: usize,
    pub kind: i32,
    pub bytes: &'a [u8],
}

impl Voxels<'_> {
    pub fn count(&self) -> usize {
        self.extent.iter().product()
    }

    /// Whether the voxels are of a type this module reads.
    pub fn plain(kind: i32) -> bool {
        matches!(
            kind,
            types::UCHAR | types::SHORT | types::USHRT | types::INT | types::LONG | types::FLOAT
        )
    }
}

/// Where a point falls in the volume.
#[derive(Clone, Copy)]
pub(crate) struct Place {
    /// The voxel it is in, [`NONE`] outside.
    pub voxel: usize,
    /// The first of the eight voxels around it, and on which axes (bits 0 to 2) there is a next one. [`NONE`]: nothing is read
    /// between voxels there (the voxel nearest to the point is outside, whichever the point was given).
    low: usize,
    next: u8,
    /// Its place between them.
    part: [f32; 3],
}

impl Place {
    pub const OUTSIDE: Place = Place {
        voxel: NONE,
        low: NONE,
        next: 0,
        part: [0.0; 3],
    };

    /// Whether the point falls in a voxel.
    pub fn inside(&self) -> bool {
        self.voxel != NONE
    }

    /// Whether it has a value.
    #[inline(always)]
    fn is_read(&self, trilinear: bool) -> bool {
        self.voxel != NONE && !(trilinear && self.low == NONE)
    }
}

/// A point moved by a matrix, every sum in `float`.
#[inline(always)]
pub(crate) fn moved(m: &Rows, [x, y, z]: [f32; 3]) -> [f32; 3] {
    m.map(|r| r[0] * x + r[1] * y + r[2] * z + r[3])
}

/// The number of the voxel a coordinate falls in, when there is one (a coordinate that is no number: none).
#[inline(always)]
pub(crate) fn voxel_of(way: Rounding, axis: usize, at: f32, n: usize) -> Option<usize> {
    let to = match (way, axis) {
        (Rounding::Round, _) => f64::from(at).round(),
        (Rounding::Tkregister, 1) => f64::from(at).ceil(),
        _ => f64::from(at).floor(),
    };
    (to >= 0.0 && to < n as f64).then_some(to as usize)
}

/// Where a point (in voxels) falls.
#[inline(always)]
pub(crate) fn place(extent: [usize; 3], way: Rounding, at: [f32; 3]) -> Place {
    let [nx, ny, nz] = extent;
    let find = |k: usize| voxel_of(way, k, at[k], extent[k]);
    let (Some(i), Some(j), Some(k)) = (find(0), find(1), find(2)) else {
        return Place::OUTSIDE;
    };
    let index = |i: usize, j: usize, k: usize| i + nx * (j + ny * k);
    let mut low = [0; 3];
    let mut next = 0;
    let mut part = [0.0; 3];
    for (a, n) in [nx, ny, nz].into_iter().enumerate() {
        // (FreeSurfer takes a point beyond the outermost voxels' centres for one on them)
        let c = at[a].max(0.0);
        let down = c.floor();
        part[a] = c - down;
        low[a] = down as usize;
        next |= u8::from(low[a] + 1 < n) << a;
    }
    let near = (0..3).all(|k| voxel_of(Rounding::Round, k, at[k], extent[k]).is_some());
    Place {
        voxel: index(i, j, k),
        low: if near {
            index(low[0], low[1], low[2])
        } else {
            NONE
        },
        next,
        part,
    }
}

/// How the points of a vertex become its value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Gather {
    /// Their mean.
    Mean,
    Largest,
}

/// The values wanted.
pub(crate) struct Wanted<'a> {
    /// The places of every point: all vertices' first points, then their second ones, ...
    pub places: &'a [Place],
    pub vertices: usize,
    pub steps: usize,
    /// Between voxels, or the voxel itself.
    pub trilinear: bool,
    pub gather: Gather,
}

/// The voxels' frames side by side: `rows[k * frames ..][.. frames]` those of the `k`-th voxel touched.
pub(super) struct Table {
    /// The number of each voxel's row; none: each voxel has its own number (a single frame).
    row: Option<Vec<u32>>,
    values: Vec<f32>,
    pub(super) frames: usize,
}

impl Table {
    /// A table without its values, and the voxels it has rows for, in the volume's order.
    pub(super) fn bare(extent: [usize; 3], frames: usize, w: &Wanted) -> (Table, Vec<usize>) {
        const TOUCHED: u32 = 1;
        let mut row = vec![0u32; extent.iter().product()];
        for p in w.places.iter().filter(|p| p.is_read(w.trilinear)) {
            if w.trilinear {
                corners(extent, p)
                    .into_iter()
                    .for_each(|c| row[c] = TOUCHED);
            } else {
                row[p.voxel] = TOUCHED;
            }
        }
        let mut touched = Vec::new();
        for (c, r) in row.iter_mut().enumerate() {
            if *r == TOUCHED {
                *r = touched.len() as u32;
                touched.push(c);
            }
        }
        let table = Table {
            row: Some(row),
            values: larmorx_core::pages::zeros(touched.len() * frames),
            frames,
        };
        (table, touched)
    }

    /// The rows of some voxels at a time.
    pub(super) fn rows(&mut self, voxels: usize) -> impl Iterator<Item = &mut [f32]> {
        self.values.chunks_mut((voxels * self.frames).max(1))
    }

    /// Puts some volumes' values of all its voxels, a volume after the other, into the frames from `first` on.
    pub(super) fn put(&mut self, first: usize, volumes: &[f32]) {
        let n = self.values.len() / self.frames.max(1);
        for (k, row) in self.values.chunks_mut(self.frames).enumerate() {
            for (x, v) in row[first..].iter_mut().zip(volumes[k..].iter().step_by(n)) {
                *x = *v;
            }
        }
    }

    /// A voxel's frames.
    #[inline(always)]
    pub(super) fn of(&self, voxel: usize) -> &[f32] {
        let k = match &self.row {
            None => voxel,
            Some(r) => r[voxel] as usize,
        };
        &self.values[k * self.frames..][..self.frames]
    }

    /// Out of a volume that is read whole.
    pub(super) fn new(v: &Voxels, w: &Wanted, threads: usize) -> Table {
        match v.kind {
            types::UCHAR => Table::read(v, w, threads, |[b]: [u8; 1]| f32::from(b)),
            types::SHORT => Table::read(v, w, threads, |b| f32::from(i16::from_le_bytes(b))),
            types::USHRT => Table::read(v, w, threads, |b| f32::from(u16::from_le_bytes(b))),
            types::INT => Table::read(v, w, threads, |b| i32::from_le_bytes(b) as f32),
            types::LONG => Table::read(v, w, threads, |b| i64::from_le_bytes(b) as f32),
            _ => Table::read(v, w, threads, f32::from_le_bytes),
        }
    }

    fn read<const N: usize>(
        v: &Voxels,
        w: &Wanted,
        threads: usize,
        to: impl Fn([u8; N]) -> f32 + Sync,
    ) -> Table {
        let (n, frames) = (v.count(), v.frames);
        let from = v.bytes.as_chunks::<N>().0;
        if frames <= 1 {
            let values = from[..n].iter().map(|&b| to(b)).collect();
            return Table {
                row: None,
                values,
                frames: 1,
            };
        }
        let (mut table, touched) = Table::bare(v.extent, frames, w);
        let some = 256;
        let values = table.values.chunks_mut(some * frames);
        let jobs = touched.chunks(some).zip(values);
        each(threads, jobs.collect(), |(voxels, values)| {
            // (a few frames at a time: as many streams as the processor follows)
            for first in (0..frames).step_by(LANES) {
                let last = (first + LANES).min(frames);
                for (c, to_row) in voxels.iter().zip(values.chunks_mut(frames)) {
                    for (f, x) in (first..last).zip(&mut to_row[first..last]) {
                        *x = to(from[f * n + c]);
                    }
                }
            }
        });
        table
    }
}

/// The eight voxels around a place: slices fastest, then rows, then columns.
#[inline(always)]
fn corners([nx, ny, _]: [usize; 3], p: &Place) -> [usize; 8] {
    let up = |a: u32, step: usize| if p.next >> a & 1 != 0 { step } else { 0 };
    let (x, y, z) = (up(0, 1), up(1, nx), up(2, nx * ny));
    let l = p.low;
    [
        l,
        l + z,
        l + y,
        l + y + z,
        l + x,
        l + x + z,
        l + x + y,
        l + x + y + z,
    ]
}

/// The eight voxels' shares, in the same order.
#[inline(always)]
fn shares(part: [f32; 3]) -> [f64; 8] {
    let [x, y, z] = part.map(f64::from);
    let (u, v, w) = (1.0 - x, 1.0 - y, 1.0 - z);
    let (a, b, c, d) = (u * v, u * y, x * v, x * y);
    [a * w, a * z, b * w, b * z, c * w, c * z, d * w, d * z]
}

/// The weighted sums of eight rows, `N` frames of them.
#[inline(always)]
fn blend<const N: usize>(w: &[f64; 8], rows: &[&[f32]; 8], from: usize) -> [f32; N] {
    let r: [&[f32; N]; 8] =
        std::array::from_fn(|k| rows[k][from..].first_chunk().expect("a whole piece"));
    let mut to = [0.0; N];
    for i in 0..N {
        let mut sum = w[0] * f64::from(r[0][i]);
        sum += w[1] * f64::from(r[1][i]);
        sum += w[2] * f64::from(r[2][i]);
        sum += w[3] * f64::from(r[3][i]);
        sum += w[4] * f64::from(r[4][i]);
        sum += w[5] * f64::from(r[5][i]);
        sum += w[6] * f64::from(r[6][i]);
        sum += w[7] * f64::from(r[7][i]);
        to[i] = sum as f32;
    }
    to
}

/// The same sum with the bits an x86-64 processor gives what is not a number.
fn blend_odd(w: &[f64; 8], rows: &[&[f32]; 8], f: usize) -> f32 {
    let term = |k: usize| mul64(w[k], widen(rows[k][f]));
    narrow((1..8).fold(term(0), |s, k| add64(s, term(k))))
}

/// The points of a few vertices, all frames.
struct Few<'a> {
    of: &'a Wanted<'a>,
    table: &'a Table,
    extent: [usize; 3],
    /// The first vertex.
    first: usize,
    /// `frames` numbers a vertex.
    to: &'a mut [f32],
}

impl Few<'_> {
    /// `N` frames from `from` on of a point.
    #[inline(always)]
    fn point<const N: usize>(&self, w: &[f64; 8], rows: &[&[f32]; 8], from: usize) -> [f32; N] {
        if self.of.trilinear {
            blend::<N>(w, rows, from)
        } else {
            *rows[0][from..].first_chunk().expect("a whole piece")
        }
    }

    #[inline(always)]
    fn add<const N: usize>(&self, step: usize, had: &mut [f32; N], v: [f32; N]) {
        match (step, self.of.gather) {
            (0, _) => *had = v,
            (_, Gather::Mean) => {
                for i in 0..N {
                    had[i] += v[i];
                }
            }
            (_, Gather::Largest) => {
                for i in 0..N {
                    had[i] = if had[i] < v[i] { v[i] } else { had[i] };
                }
            }
        }
    }
}

impl Kernel for Few<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let frames = self.table.frames;
        let vertices = self.to.len() / frames;
        for v in 0..vertices {
            for step in 0..self.of.steps {
                let p = &self.of.places[step * self.of.vertices + self.first + v];
                if !p.is_read(self.of.trilinear) {
                    // (0: the largest value, it may be, and added it makes a zero below 0 one above)
                    if step > 0 {
                        let largest = self.of.gather == Gather::Largest;
                        for had in &mut self.to[v * frames..][..frames] {
                            *had = match largest {
                                true if *had < 0.0 => 0.0,
                                true => *had,
                                false => *had + 0.0,
                            };
                        }
                    }
                    continue;
                }
                let (w, rows) = if self.of.trilinear {
                    let c = corners(self.extent, p);
                    (shares(p.part), c.map(|c| self.table.of(c)))
                } else {
                    ([0.0; 8], [self.table.of(p.voxel); 8])
                };
                let mut f = 0;
                while f + LANES <= frames {
                    let new = self.point::<LANES>(&w, &rows, f);
                    let at = v * frames + f;
                    let mut had = *self.to[at..].first_chunk::<LANES>().expect("a whole piece");
                    self.add(step, &mut had, new);
                    self.to[at..at + LANES].copy_from_slice(&had);
                    f += LANES;
                }
                while f < frames {
                    let new = self.point::<1>(&w, &rows, f);
                    let mut had = [self.to[v * frames + f]];
                    self.add(step, &mut had, new);
                    self.to[v * frames + f] = had[0];
                    f += 1;
                }
            }
        }
    }
}

impl Wanted<'_> {
    /// A vertex's sum in one frame where a value is not a number or infinite: what x86-64 gives.
    fn odd(&self, table: &Table, extent: [usize; 3], v: usize, f: usize) -> f32 {
        let mut sum = 0f32;
        for step in 0..self.steps {
            let p = &self.places[step * self.vertices + v];
            let new = if !p.is_read(self.trilinear) {
                0.0
            } else if self.trilinear {
                let rows = corners(extent, p).map(|c| table.of(c));
                blend_odd(&shares(p.part), &rows, f)
            } else {
                table.of(p.voxel)[f]
            };
            sum = match (step, self.gather) {
                (0, _) => new,
                (_, Gather::Mean) => add32(sum, new),
                (_, Gather::Largest) if sum < new => new,
                _ => sum,
            };
        }
        sum
    }

    /// The values: `vertices` numbers a frame, as a volume's bytes.
    pub(super) fn values(&self, table: &Table, extent: [usize; 3], to: &mut [u8], threads: usize) {
        let (n, frames) = (self.vertices, table.frames);
        let to = to.as_chunks_mut::<4>().0;
        // each job's vertices in every frame
        let jobs = n.div_ceil(BLOCK);
        let mut parts: Vec<Vec<&mut [[u8; 4]]>> =
            (0..jobs).map(|_| Vec::with_capacity(frames)).collect();
        for frame in to.chunks_mut(n.max(1)) {
            for (k, piece) in frame.chunks_mut(BLOCK).enumerate() {
                parts[k].push(piece);
            }
        }
        let part = 1.0 / self.steps as f64;
        let mean = self.gather == Gather::Mean && self.steps > 1;
        each(
            threads,
            parts.into_iter().enumerate().collect(),
            |(k, mut frames_of)| {
                let size = frames_of.first().map_or(0, |p| p.len());
                let mut some = vec![0f32; FEW * frames];
                for first in (0..size).step_by(FEW) {
                    let few = FEW.min(size - first);
                    let some = &mut some[..few * frames];
                    some.fill(0.0);
                    let first_vertex = k * BLOCK + first;
                    wide::run(Few {
                        of: self,
                        table,
                        extent,
                        first: first_vertex,
                        to: some,
                    });
                    for (f, frame) in frames_of.iter_mut().enumerate() {
                        for (i, x) in frame[first..first + few].iter_mut().enumerate() {
                            let mut value = some[i * frames + f];
                            if !value.is_finite() {
                                value = self.odd(table, extent, first_vertex + i, f);
                            }
                            if mean {
                                value = narrow(mul64(part, widen(value)));
                            }
                            *x = value.to_le_bytes();
                        }
                    }
                }
            },
        );
    }
}

/// The places of the vertices' points, moved by `at` from the surface's coordinates to voxels.
pub(crate) fn places(
    vertices: usize,
    steps: usize,
    threads: usize,
    at: impl Fn(usize, usize) -> Place + Sync,
) -> Vec<Place> {
    let mut to = vec![Place::OUTSIDE; vertices * steps];
    let jobs = to.chunks_mut(BLOCK).enumerate().collect();
    each(threads, jobs, |(k, piece)| {
        for (i, p) in piece.iter_mut().enumerate() {
            let k = k * BLOCK + i;
            *p = at(k / vertices, k % vertices);
        }
    });
    to
}

/// A vertex's point `d` along its normal.
#[inline(always)]
pub(crate) fn along(at: &Columns, normal: &[[f32; 4]], v: usize, d: f32) -> [f32; 3] {
    let x = at.at(v);
    if d == 0.0 {
        return x;
    }
    let n = &normal[v];
    std::array::from_fn(|k| x[k] + d * n[k])
}
