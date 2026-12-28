// SPDX-License-Identifier: Apache-2.0
//! The image to either side of a patch (`specs/mris_fix_topology.md` §4b step 5, §4c step 7): the signed distance of every voxel of a box
//! around the defect, at half a millimetre, to the surface with the patch in it; what lies inside should be white, what lies outside gray.
//!
//! Most of the surface near a defect is the same for every patch: its faces are measured once. How far a voxel lies from it is the same for
//! every patch; on which side it lies is so too, but for the voxels nearest to a corner or an edge a patch may join, whose direction hangs
//! on the patch: these voxels are listed by corner and edge, and only their sides are asked for each patch. The patch's own faces are
//! measured sixteen voxels at a time, and only where a face can be nearer than what a voxel has already: the disc around the face says so.
//! A voxel holds its distance and side as one whole number, the smaller of two of which is the nearer, the outer one of two equal ones.

use larmorx_core::math;
use larmorx_core::wide::{self, Kernel};
use larmorx_fs_surf::shape::Four;
use larmorx_fs_surf::threads::{each, pieces};

use super::bench::Bench;
use super::corrected::Corrected;
use super::grid::Image;
use super::moves::{Lay, face_normal};
use super::patch::Patch;
use super::statistics::{Around, nearest};

type Point = [f32; 3];

/// A distance no face gave, and half a millimetre: what is nearer counts for neither side.
const FAR: u32 = 1000f32.to_bits() << 1;
const HALF: u32 = 0.5f32.to_bits();

/// How many voxels are measured at a time.
const LANES: usize = 16;

/// The box around a defect. Its rows lie `stride` numbers apart, so that a piece of a row can be taken whole wherever it begins.
pub(crate) struct Volume {
    size: [usize; 3],
    stride: usize,
    low: Point,
    per_mm: f32,
    /// The logarithms of how usual each voxel's intensity is as white and as gray.
    white: Vec<f32>,
    gray: Vec<f32>,
    /// The voxels that count, in order.
    looked: Vec<u32>,
    mean_logs: [f32; 2],
    /// The coordinates of the voxels on each axis.
    places: [Vec<f32>; 3],
    /// The distances to the surface without a patch, as far as their sides are known; 0 where nobody asks.
    fixed: Vec<u32>,
    /// The voxels whose side hangs on the patch, and the defect's vertices' voxels.
    open: Vec<Open>,
    voxels: Vec<Waiting>,
    own: Vec<Option<u32>>,
    /// Per vertex of the bench the sum of its faces' directions by their angles there.
    pseudo: Vec<Point>,
    angles: Angles,
}

/// A corner or an edge of the surface around a defect that a patch may join: its voxels are a piece of the list, up to `end`.
struct Open {
    what: Joint,
    end: usize,
}

/// What a patch may join.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Joint {
    /// A vertex of the bench.
    Corner(u32),
    /// The edge of one of the bench's faces that begins at its corner of this number.
    Edge(u32, u8),
}

/// A voxel nearest to a corner or an edge: the way to it, how far it is (as in a voxel's number), and which it is.
#[derive(Clone, Copy, Debug)]
struct Waiting {
    way: Point,
    far: u32,
    voxel: u32,
}

/// The voxels a face is measured from.
#[derive(Clone, Copy, Debug)]
struct Span {
    low: [usize; 3],
    high: [usize; 3],
}

/// A face as the voxels around it see it: its corners, its direction, and the directions at its corners and edges.
#[derive(Clone, Copy, Debug, Default)]
struct Facet {
    q: [Point; 3],
    n: Point,
    corner: [Point; 3],
    edge: [Point; 3],
}

#[inline(always)]
fn dot(a: Point, b: Point) -> f32 {
    (a[0] * b[0] + a[1] * b[1]) + a[2] * b[2]
}

#[inline(always)]
fn less(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline(always)]
fn plus(a: Point, b: Point) -> Point {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline(always)]
fn three(q: &Four) -> Point {
    [q[0], q[1], q[2]]
}

/// How a face's angles are taken.
#[derive(Clone, Copy, Debug)]
struct Angles {
    glibc: bool,
    /// The least cosine: FreeSurfer's is 0, so that it takes a right angle for every obtuse one (FS-2207).
    least: f32,
}

/// A face's angle at its corner `k`.
fn angle(q: [&Four; 3], k: usize, how: Angles) -> f32 {
    let o = three(q[k]);
    let a = less(three(q[(k + 1) % 3]), o);
    let b = less(three(q[(k + 2) % 3]), o);
    // (by one length after the other: observed where the directions cancel)
    let c = (dot(a, b) / dot(a, a).sqrt() / dot(b, b).sqrt()).clamp(how.least, 1.0);
    if how.glibc {
        math::acosf_glibc(c)
    } else {
        math::acosf(c)
    }
}

/// Where the voxels are.
#[derive(Clone, Copy)]
struct Rows<'a> {
    stride: usize,
    up: usize,
    places: &'a [Vec<f32>; 3],
    span: Span,
}

/// A facet with what of its sides is the same for every voxel.
#[derive(Clone, Copy)]
struct Sides {
    q: [Point; 3],
    n: Point,
    corner: [Point; 3],
    edge: [Point; 3],
    /// The way along each edge, its square, and the way across it in the face.
    along: [Point; 3],
    long: [f32; 3],
    across: [Point; 3],
}

impl Sides {
    #[inline(always)]
    fn of(f: &Facet) -> Sides {
        let Facet { q, n, corner, edge } = *f;
        let along = [less(q[1], q[0]), less(q[2], q[1]), less(q[0], q[2])];
        Sides {
            q,
            n,
            corner,
            edge,
            along,
            long: along.map(|e| dot(e, e)),
            across: along.map(|e| {
                [
                    n[1] * e[2] - n[2] * e[1],
                    n[2] * e[0] - n[0] * e[2],
                    n[0] * e[1] - n[1] * e[0],
                ]
            }),
        }
    }
}

/// Sixteen voxels as a facet sees them: their numbers (how far, on which side), and by which part of it: 0 its inside, 1 to 3 a corner,
/// 4 to 6 an edge.
#[inline(always)]
fn see(f: &Sides, xs: &[f32; LANES], py: f32, pz: f32) -> ([u32; LANES], [u32; LANES]) {
    const THIRD: f32 = 0.333_333_3;
    // (by value: the compiler would gather each lane's own copy otherwise)
    let Sides {
        q,
        n,
        corner: toward,
        edge: over_edge,
        along: e,
        long,
        across: m,
    } = *f;
    let (mut keys, mut parts) = ([0; LANES], [0; LANES]);
    for ((key, part), &px) in keys.iter_mut().zip(&mut parts).zip(xs) {
        let p = [px, py, pz];
        let v = [less(p, q[0]), less(p, q[1]), less(p, q[2])];
        let side = [dot(v[0], m[0]), dot(v[1], m[1]), dot(v[2], m[2])];
        let inside = (side[0] >= 0.0) & (side[1] >= 0.0) & (side[2] >= 0.0);
        let sum = plus(plus(v[0], v[1]), v[2]);
        let up = dot(n, [sum[0] * THIRD, sum[1] * THIRD, sum[2] * THIRD]);
        // the three corners: how far, on which side
        let corner = [dot(v[0], v[0]), dot(v[1], v[1]), dot(v[2], v[2])];
        let over = [
            dot(toward[0], v[0]),
            dot(toward[1], v[1]),
            dot(toward[2], v[2]),
        ];
        let aside = [
            dot(over_edge[0], v[0]),
            dot(over_edge[1], v[1]),
            dot(over_edge[2], v[2]),
        ];
        let (mut best, mut out, mut by) = (f32::INFINITY, 0f32, 0u32);
        // (each edge by itself: a loop over them would be taken before the one over the voxels)
        macro_rules! edge {
            ($i:expr, $j:expr) => {
                let t = dot(v[$i], e[$i]);
                let on = corner[$i] - t * t / long[$i];
                let on = if on > 0.0 { on } else { 0.0 };
                let beside = aside[$i];
                let (far, way, which) = if t < 0.0 {
                    (corner[$i], over[$i], 1 + $i)
                } else if t < long[$i] {
                    (on, beside, 4 + $i)
                } else {
                    (corner[$j], over[$j], 1 + $j)
                };
                let take = (side[$i] <= 0.0) & (far < best);
                best = if take { far } else { best };
                out = if take { way } else { out };
                by = if take { which } else { by };
            };
        }
        edge!(0, 1);
        edge!(1, 2);
        edge!(2, 0);
        let far = if inside { up.abs() } else { best.sqrt() };
        let out = if inside { up } else { out };
        *part = if inside { 0 } else { by };
        *key = (far.to_bits() << 1) | (1 - u32::from(out > 0.0));
    }
    (keys, parts)
}

/// A disc that holds a face, a little larger than it need be: no voxel is nearer to the face than to the disc.
#[derive(Clone, Copy)]
struct Disc {
    middle: Point,
    n: Point,
    reach: f32,
    /// More than rounding can move a distance.
    more: f32,
}

/// A row of voxels as a disc sees it: how far off its middle (squared) and how high above it the row lies, without the way along the row.
#[derive(Clone, Copy)]
struct Beside {
    far: f32,
    up: f32,
}

impl Disc {
    /// Without an end for a face so thin that its direction, and with it the distances FreeSurfer has, may be anything.
    fn around(f: &Facet) -> Disc {
        let q = f.q;
        let middle: Point = std::array::from_fn(|k| (q[0][k] + q[1][k] + q[2][k]) / 3.0);
        let far = q.map(|q| dot(less(q, middle), less(q, middle)));
        let far = far.into_iter().fold(0f32, f32::max).sqrt();
        let (x, y) = (less(q[1], q[0]), less(q[2], q[0]));
        let n = [
            x[1] * y[2] - x[2] * y[1],
            x[2] * y[0] - x[0] * y[2],
            x[0] * y[1] - x[1] * y[0],
        ];
        let is_whole =
            dot(n, n) > 1e-6 * (dot(x, x) * dot(y, y)) && (dot(f.n, f.n) - 1.0).abs() < 1e-3;
        Disc {
            middle,
            n: f.n,
            reach: if is_whole { far } else { f32::INFINITY },
            more: 0.01 + 0.01 * far,
        }
    }

    #[inline(always)]
    fn beside(&self, py: f32, pz: f32) -> Beside {
        let (y, z) = (py - self.middle[1], pz - self.middle[2]);
        Beside {
            far: y * y + z * z,
            up: self.n[1] * y + self.n[2] * z,
        }
    }

    /// Which of the first `many` of sixteen voxels could be nearer to the face than what they have, and whether any could. (A voxel at the
    /// height `h` above the disc's plane and `l` off its axis is `sqrt(h² + (l - r)²)` away from it, where `l` is more than `r`.)
    #[inline(always)]
    fn may_be_nearer(
        &self,
        keys: &[u32; LANES],
        xs: &[f32; LANES],
        beside: Beside,
        many: usize,
    ) -> ([bool; LANES], bool) {
        let wide = self.reach * self.reach;
        let mut may = [false; LANES];
        let mut any = false;
        for i in 0..LANES {
            let near = f32::from_bits(keys[i] >> 1) + self.more;
            let x = xs[i] - self.middle[0];
            let far = x * x + beside.far;
            let up = self.n[0] * x + beside.up;
            let off = far - up * up;
            // sqrt(off) more than r, and up² + (sqrt(off) - r)² more than near²
            let left = (far + wide) - near * near;
            let farther = (off > wide) & (left > 0.0) & (left * left > 4.0 * wide * off);
            let above = up * up > near * near;
            may[i] = (i < many) & (keys[i] != 0) & !(farther | above);
            any |= may[i];
        }
        (may, any)
    }
}

/// The distances of the voxels around a facet, joined with those they have.
struct Nearer<'a> {
    keys: &'a mut [u32],
    rows: Rows<'a>,
    f: &'a Facet,
    disc: Disc,
}

impl Kernel for Nearer<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let Nearer {
            keys,
            rows,
            f,
            disc,
        } = self;
        let f = Sides::of(f);
        rows.each_piece(disc, |at, xs, beside, py, pz, many| {
            let Some(keys) = keys[at..].first_chunk_mut::<LANES>() else {
                return;
            };
            let (may, any) = disc.may_be_nearer(keys, xs, beside, many);
            if any {
                let (mine, _) = see(&f, xs, py, pz);
                for i in 0..LANES {
                    let take = may[i] & (mine[i] < keys[i]);
                    keys[i] = if take { mine[i] } else { keys[i] };
                }
            }
        });
    }
}

/// The voxels around a facet that lie as near to it as to anything: which, their numbers, and by which part of it.
struct Nearest<'a> {
    keys: &'a [u32],
    rows: Rows<'a>,
    f: &'a Facet,
    disc: Disc,
    found: &'a mut Vec<([u32; 3], Point)>,
}

impl Kernel for Nearest<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let Nearest {
            keys,
            rows,
            f,
            disc,
            found,
        } = self;
        let f = Sides::of(f);
        rows.each_piece(disc, |at, xs, beside, py, pz, many| {
            let Some(keys) = keys[at..].first_chunk::<LANES>() else {
                return;
            };
            let (may, any) = disc.may_be_nearer(keys, xs, beside, many);
            if any {
                let (mine, parts) = see(&f, xs, py, pz);
                for i in 0..LANES {
                    if may[i] & (mine[i] >> 1 == keys[i] >> 1) {
                        found.push(([(at + i) as u32, mine[i], parts[i]], [xs[i], py, pz]));
                    }
                }
            }
        });
    }
}

impl Rows<'_> {
    /// Each piece of a row of the span: its first voxel, its places along the row, how the disc sees the row, the row's
    /// other two places, and how many of the piece's voxels are the span's.
    #[inline(always)]
    fn each_piece(
        &self,
        disc: Disc,
        mut work: impl FnMut(usize, &[f32; LANES], Beside, f32, f32, usize),
    ) {
        let (low, high) = (self.span.low, self.span.high);
        for z in low[2]..=high[2] {
            for y in low[1]..=high[1] {
                let (py, pz) = (self.places[1][y], self.places[2][z]);
                let beside = disc.beside(py, pz);
                let row = (z * self.up + y) * self.stride;
                let mut x = low[0];
                while x <= high[0] {
                    let Some(xs) = self.places[0][x..].first_chunk::<LANES>() else {
                        return;
                    };
                    work(row + x, xs, beside, py, pz, high[0] - x + 1);
                    x += LANES;
                }
            }
        }
    }
}

/// A face without a direction, its corners on one line: FreeSurfer takes every voxel it looks at for one on the face. It looks at those
/// that such a face could be nearer to than what they have, so the faces' order counts here: the surface's.
fn flatten(keys: &mut [u32], rows: Rows, q: [Point; 3]) {
    let c: Point =
        std::array::from_fn(|k| (0.33 * f64::from((q[0][k] + q[1][k]) + q[2][k])) as f32);
    let far = q
        .map(|q| dot(less(c, q), less(c, q)))
        .into_iter()
        .fold(0f32, f32::max);
    let reach = (1.01 * f64::from(far.sqrt())) as f32;
    let (span, places) = (rows.span, rows.places);
    for z in span.low[2]..=span.high[2] {
        for y in span.low[1]..=span.high[1] {
            for x in span.low[0]..=span.high[0] {
                let v = less([places[0][x], places[1][y], places[2][z]], c);
                let i = (z * rows.up + y) * rows.stride + x;
                let near = f32::from_bits(keys[i] >> 1) + reach;
                if 0.98 * f64::from(dot(v, v)) <= f64::from(near * near) {
                    keys[i] = keys[i].min(1);
                }
            }
        }
    }
}

impl Volume {
    /// Whether it is too small to be looked at.
    pub fn is_small(&self) -> bool {
        self.size.iter().any(|&n| n <= 5)
    }

    pub fn size(&self) -> [usize; 3] {
        self.size
    }

    /// The logarithms of the white and of the gray counts, row after row.
    pub fn logs(&self) -> [Vec<f32>; 2] {
        [&self.white, &self.gray].map(|of| {
            let rows = of.chunks(self.stride);
            rows.flat_map(|r| &r[..self.size[0]]).copied().collect()
        })
    }

    fn rows(&self, span: Span) -> Rows<'_> {
        Rows {
            stride: self.stride,
            up: self.size[1],
            places: &self.places,
            span,
        }
    }

    /// The voxel of a coordinate, on the axis `k`.
    fn voxel(&self, q: f32, k: usize) -> i32 {
        (f64::from(self.per_mm * (q - self.low[k])) + 0.5) as i32
    }

    /// The voxels a face is measured from, when there are any.
    fn span(&self, q: &[Point; 3]) -> Option<Span> {
        let reach = (2.0 * self.per_mm) as i32;
        let mut s = Span {
            low: [0; 3],
            high: [0; 3],
        };
        for k in 0..3 {
            let v = q.map(|q| self.voxel(q[k], k));
            let low = v[0].min(v[1]).min(v[2]) - reach;
            let high = v[0].max(v[1]).max(v[2]) + reach;
            let last = self.size[k] as i32 - 1;
            if high < 0 || low > last {
                return None;
            }
            s.low[k] = low.max(0) as usize;
            s.high[k] = high.min(last) as usize;
        }
        Some(s)
    }

    /// The low corner of the box around the bench's possible edges, and its voxels.
    fn corner(b: &Bench, per_mm: i32) -> (Point, [usize; 3]) {
        let (mut low, mut high) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for v in b.edges.iter().flat_map(|e| e.ends) {
            let q = b.at[v as usize];
            for k in 0..3 {
                low[k] = low[k].min(q[k]);
                high[k] = high[k].max(q[k]);
            }
        }
        let low = low.map(|l| l - 1.0);
        let high = high.map(|h| h + 1.0);
        let per_mm = per_mm as f32;
        let size = std::array::from_fn(|k| (per_mm * (high[k] - low[k])).ceil() as usize);
        (low, size)
    }

    /// The box around the bench's patches.
    pub fn new(
        c: &Corrected,
        b: &Bench,
        image: &Image,
        around: &Around,
        per_mm: i32,
        reproduce: bool,
        threads: usize,
    ) -> Volume {
        let (low, size) = Volume::corner(b, per_mm);
        let per_mm = per_mm as f32;
        let mut places: [Vec<f32>; 3] =
            std::array::from_fn(|k| (0..size[k]).map(|i| low[k] + i as f32 / per_mm).collect());
        let stride = (size[0] + LANES - 1).next_multiple_of(LANES);
        places[0].resize(stride, 0.0);
        let n = stride * size[1] * size[2];
        let mut v = Volume {
            size,
            stride,
            low,
            per_mm,
            white: vec![0.0; n],
            gray: vec![0.0; n],
            looked: Vec::new(),
            mean_logs: around.mean_logs,
            places,
            fixed: vec![0; n],
            open: Vec::new(),
            voxels: Vec::new(),
            own: Vec::new(),
            pseudo: Vec::new(),
            angles: Angles {
                glibc: super::GLIBC,
                least: if reproduce { 0.0 } else { -1.0 },
            },
        };
        let mut seen = vec![false; n];
        {
            let places = &v.places;
            let jobs = pieces(&mut v.white, stride)
                .into_iter()
                .zip(pieces(&mut v.gray, stride))
                .zip(pieces(&mut seen, stride));
            each(
                threads,
                jobs.collect(),
                |(((first, white), (_, gray)), (_, seen))| {
                    let r = first / stride;
                    let (y, z) = (r % size[1], r / size[1]);
                    for x in 0..size[0] {
                        let i = image.at([places[0][x], places[1][y], places[2][z]].map(f64::from));
                        // (stored as a byte, whole numbers only: FS-1530)
                        seen[x] = i as i32 as u8 != 0;
                        let bin = |v: f64| nearest(v).clamp(0, 255) as usize;
                        white[x] = around.white[bin(i.min(around.means[0].into()))];
                        gray[x] = around.gray[bin(i.max(around.means[1].into()))];
                    }
                },
            );
        }
        let [across, up, deep] = size.map(|n| 3..n.saturating_sub(3));
        for z in deep {
            for y in up.clone() {
                for x in across.clone() {
                    let i = (z * size[1] + y) * stride + x;
                    if seen[i] {
                        v.looked.push(i as u32);
                    }
                }
            }
        }
        v.own = (0..b.kept)
            .map(|u| {
                let q = b.at[u];
                let x: [i32; 3] = std::array::from_fn(|k| v.voxel(q[k], k));
                let inside = (0..3).all(|k| (0..size[k] as i32).contains(&x[k]));
                let [x, y, z] = x.map(|x| x as usize);
                inside.then(|| ((z * size[1] + y) * stride + x) as u32)
            })
            .collect();
        for &i in v.looked.iter().chain(v.own.iter().flatten()) {
            v.fixed[i as usize] = FAR;
        }
        v.measure_fixed(c, b, threads);
        // (what lies nearer than half a millimetre to the surface without the patch never counts)
        let own: std::collections::HashSet<u32> = v.own.iter().flatten().copied().collect();
        let fixed = &mut v.fixed;
        v.looked.retain(|i| {
            let key = &mut fixed[*i as usize];
            let counts = *key >> 1 > HALF;
            if !counts && !own.contains(i) {
                *key = 0;
            }
            counts
        });
        v
    }

    /// The distances to the surface without a patch, and the voxels whose side hangs on the patch.
    fn measure_fixed(&mut self, c: &Corrected, b: &Bench, threads: usize) {
        // the bench's vertices whose lists are there: a patch may join them
        let mut here = std::collections::HashMap::new();
        for (i, &v) in b.global[..b.listed].iter().enumerate() {
            here.insert(v, i as u32);
        }
        let q = |v: u32| &c.original[v as usize];
        let normal = |f: usize| three(&face_normal(c.faces[f].map(q)));
        let pseudo = |v: u32| {
            let mut n = [0f32; 3];
            for k in &c.corners[v as usize] {
                let t = c.faces[k.face()];
                let a = angle(t.map(q), k.place(), self.angles);
                n = plus(n, normal(k.face()).map(|c| c * a));
            }
            n
        };
        // the face on the other side of the edge between two vertices
        let beside = |f: usize, v: u32, w: u32| {
            c.corners[v as usize]
                .iter()
                .map(|k| k.face())
                .find(|&g| g != f && c.faces[g].contains(&w))
        };
        let near: Vec<(u32, Span)> = {
            let mut found: Vec<Vec<(u32, Span)>> = vec![Vec::new(); c.faces.len().div_ceil(8192)];
            each(
                threads,
                found.iter_mut().enumerate().collect(),
                |(k, to)| {
                    for f in k * 8192..((k + 1) * 8192).min(c.faces.len()) {
                        if let Some(s) = self.span(&c.faces[f].map(|v| three(q(v)))) {
                            to.push((f as u32, s));
                        }
                    }
                },
            );
            found.concat()
        };
        let mut fixed = std::mem::take(&mut self.fixed);
        let mut facets = Vec::with_capacity(near.len());
        for &(f, span) in &near {
            let (f, t) = (f as usize, c.faces[f as usize]);
            let n = normal(f);
            let facet = Facet {
                q: t.map(|v| three(q(v))),
                n,
                corner: t.map(pseudo),
                edge: std::array::from_fn(|k| {
                    let other = beside(f, t[k], t[(k + 1) % 3]);
                    plus(n, other.map_or(n, normal))
                }),
            };
            // which of its parts a patch may join: a corner, an edge that has no other face yet
            let corners = t.map(|v| here.get(&v).copied());
            let mut joint = [None; 6];
            for k in 0..3 {
                let l = (k + 1) % 3;
                joint[k] = corners[k].map(Joint::Corner);
                if corners[k].is_some() && corners[l].is_some() && beside(f, t[k], t[l]).is_none() {
                    joint[3 + k] = Some(Joint::Edge(f as u32, k as u8));
                }
            }
            facets.push((facet, joint, span));
        }
        // how far each voxel lies from the nearest face: first the faces whose sides hang on nothing
        let hangs = |joint: &[Option<Joint>; 6]| joint.iter().any(Option::is_some);
        for (f, joint, span) in &facets {
            let (keys, rows) = (&mut fixed, self.rows(*span));
            if f.n == [0.0; 3] {
                flatten(keys, rows, f.q);
            } else if !hangs(joint) {
                let disc = Disc::around(f);
                wide::run(Nearer {
                    keys,
                    rows,
                    f,
                    disc,
                });
            }
        }
        let others = || {
            let all = facets.iter();
            all.filter(|(f, joint, _)| f.n != [0.0; 3] && hangs(joint))
        };
        let mut all = fixed.clone();
        for (f, _, span) in others() {
            wide::run(Nearer {
                keys: &mut all,
                rows: self.rows(*span),
                f,
                disc: Disc::around(f),
            });
        }
        let mut waiting: Vec<(Joint, Waiting)> = Vec::new();
        let mut found = Vec::new();
        for (f, joint, span) in others() {
            found.clear();
            wide::run(Nearest {
                keys: &all,
                rows: self.rows(*span),
                f,
                disc: Disc::around(f),
                found: &mut found,
            });
            for &([voxel, key, part], p) in &found {
                let what = (part as usize).checked_sub(1).and_then(|k| joint[k]);
                let to = &mut fixed[voxel as usize];
                let far = key & !1;
                match what {
                    None => *to = key.min(*to),
                    // (as near as something outside whose side is known: nothing hangs on it)
                    Some(what) if far < *to => {
                        let way = less(p, f.q[(part as usize - 1) % 3]);
                        waiting.push((what, Waiting { way, far, voxel }));
                    }
                    Some(_) => {}
                }
            }
        }
        self.fixed = fixed;
        waiting.sort_by_key(|(what, w)| (*what, w.voxel));
        waiting.dedup_by_key(|(what, w)| (*what, w.voxel));
        // (an edge's face by its number on the bench)
        let numbers = b.face_number.iter().zip(0u32..);
        let number: std::collections::HashMap<u32, u32> = numbers.map(|(&f, i)| (f, i)).collect();
        for (k, (what, w)) in waiting.iter().enumerate() {
            let what = match *what {
                Joint::Edge(f, k) => Joint::Edge(number.get(&f).copied().unwrap_or_default(), k),
                corner => corner,
            };
            match self.open.last_mut() {
                Some(o) if o.what == what => o.end = k + 1,
                _ => self.open.push(Open { what, end: k + 1 }),
            }
            self.voxels.push(*w);
        }
        self.pseudo = b.global[..b.listed].iter().map(|&v| pseudo(v)).collect();
    }

    /// How usual the image is to either side of the surface with the patch in it, and the defect's vertices' ways cut where they end near
    /// the surface.
    pub fn judge(
        &self,
        field: &mut Field,
        b: &Bench,
        patch: &Patch,
        lay: &Lay,
        moved: &mut [f32],
    ) -> f64 {
        let first = patch.first_face();
        // the directions at the patch's corners
        field.pseudo.clone_from(&self.pseudo);
        for (i, t) in patch.faces.iter().enumerate() {
            let n = three(&lay.face[first + i]);
            for (k, &v) in t.iter().enumerate() {
                let a = angle(t.map(|v| &lay.at[v as usize]), k, self.angles);
                let to = &mut field.pseudo[v as usize];
                *to = plus(*to, n.map(|c| c * a));
            }
        }
        field.keys.copy_from_slice(&self.fixed);
        // the direction of the edge that begins at the corner `k` of a face
        let across = |f: usize, k: usize| {
            let (t, n) = (patch.face(b, f), three(&lay.face[f]));
            let (v, w) = (t[k], t[(k + 1) % 3]);
            let mut around = patch.corners[v as usize].iter().map(|c| c.face());
            let other = around.find(|&g| g != f && patch.face(b, g).contains(&w));
            plus(n, other.map_or(n, |g| three(&lay.face[g])))
        };
        // the voxels next to where the patch begins: on which side they lie
        let mut from = 0;
        for o in &self.open {
            let n = match o.what {
                Joint::Corner(v) => field.pseudo[v as usize],
                Joint::Edge(f, k) => across(f as usize, k.into()),
            };
            for w in &self.voxels[from..o.end] {
                let key = w.far | (1 - u32::from(dot(n, w.way) > 0.0));
                let to = &mut field.keys[w.voxel as usize];
                *to = key.min(*to);
            }
            from = o.end;
        }
        for (i, t) in patch.faces.iter().enumerate() {
            let q = t.map(|v| three(&lay.at[v as usize]));
            let Some(span) = self.span(&q) else {
                continue;
            };
            let (keys, rows) = (&mut field.keys, self.rows(span));
            let n = three(&lay.face[first + i]);
            if n == [0.0; 3] {
                flatten(keys, rows, q);
                continue;
            }
            let f = Facet {
                q,
                n,
                corner: t.map(|v| field.pseudo[v as usize]),
                edge: std::array::from_fn(|k| across(first + i, k)),
            };
            wide::run(Nearer {
                keys,
                rows,
                f: &f,
                disc: Disc::around(&f),
            });
        }
        let mut sums = self.mean_logs;
        let mut counts = [1f32; 2];
        let mut most = 0u32;
        for &i in &self.looked {
            let key = field.keys[i as usize];
            if key == FAR {
                continue;
            }
            let far = key >> 1;
            most = most.max(far);
            if far > HALF {
                let (k, of) = if key & 1 == 1 {
                    (0, &self.white)
                } else {
                    (1, &self.gray)
                };
                sums[k] += of[i as usize];
                counts[k] += 1.0;
            }
        }
        let most = f32::from_bits(most).clamp(1.0, 2.0);
        for (m, own) in moved.iter_mut().zip(&self.own) {
            if let Some(i) = own {
                let key = field.keys[*i as usize];
                if key != FAR {
                    let part = f32::from_bits(key >> 1) / most;
                    if part < 1.0 {
                        *m *= part;
                    }
                }
            }
        }
        f64::from(sums[0] / counts[0] + sums[1] / counts[1])
    }
}

/// The room one thread measures distances in.
pub(crate) struct Field {
    keys: Vec<u32>,
    pseudo: Vec<Point>,
}

impl Field {
    pub fn new(v: Option<&Volume>) -> Field {
        Field {
            keys: v.map_or_else(Vec::new, |v| v.fixed.clone()),
            pseudo: Vec::new(),
        }
    }
}
