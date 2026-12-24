// SPDX-License-Identifier: Apache-2.0
//! What moves a vertex (`specs/freesurfer-mris-place-surface.md` §8.5) and how far the surface is from where it shall be (§8.7).

use larmorx_core::wide::{self, Kernel};
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::lanes::{self, LANES, Many, Number, Triple};
use larmorx_fs_surf::shape::{Four, Shape};
use larmorx_fs_surf::threads::{each, pieces};

use super::buckets::Buckets;
use super::grid::{Grid, Voxel, Way, eight, gauss};
use super::targets::Target;

/// The weights of one placement, each surface's own repulsion decided.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Terms {
    pub intensity: f32,
    pub curvature: f32,
    pub tangential_spring: f32,
    pub normal_spring: f32,
    pub repulsion: f32,
    pub other_repulsion: f32,
}

/// A surface the vertices are pushed away from.
pub(crate) struct Other {
    pub at: Vec<Four>,
    pub normal: Vec<Four>,
}

/// The image the vertices move in.
pub(crate) struct Field<'a, T> {
    pub volume: &'a Grid<T>,
    pub way: &'a Way,
    /// The volume's smallest voxel size, mm.
    pub voxel: f64,
}

#[inline(always)]
fn three(p: &Four) -> [f32; 3] {
    [p[0], p[1], p[2]]
}

#[inline(always)]
fn less(a: &Four, b: &Four) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline(always)]
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] * b[0] + a[1] * b[1]) + a[2] * b[2]
}

/// How much a repulsion grows its distance before it is raised to a power.
const NEAR: f64 = 0.25;

/// A distance made ready for the repulsions.
#[inline(always)]
fn repelled(d: [f32; 3]) -> (f32, f32) {
    let l = dot(d, d).sqrt();
    (l, (f64::from(l) + NEAR) as f32)
}

/// A few vertices' work given to a thread.
const PIECE: usize = 1024;

/// The weights at the places along the normal where a volume's change is felt, for one smoothing.
struct Feel {
    sigma: f32,
    /// Four places at a time, those that are not needed with the weight 0.
    at: Vec<([f64; 4], [f64; 4])>,
    sum: f64,
}

/// What the terms of one step are made of.
pub(crate) struct Sources<'a, T> {
    pub field: &'a Field<'a, T>,
    pub terms: &'a Terms,
    pub targets: &'a [Target],
    /// The scale's smoothing, for a target that has none of its own.
    pub sigma: f64,
    pub other: Option<&'a Other>,
    /// The vertices a face held back at their last step.
    pub refused: &'a [bool],
    /// The volume at the vertices, where they are now ([`errors`] keeps it).
    pub values: &'a [f64],
    pub averages: i32,
}

/// Every free vertex's pull; 0 for the still ones.
pub(crate) fn pull<T: Voxel>(
    p: &mut Process,
    s: &Shape,
    of: &Sources<T>,
) -> Result<Vec<Four>, Stop> {
    let terms = of.terms;
    // the smoothings the targets were found with: a handful
    let mut feels: Vec<Feel> = Vec::new();
    for (v, t) in of.targets.iter().enumerate() {
        if !s.is_ripped(v) && !feels.iter().any(|f| f.sigma == t.sigma) {
            let q = if t.sigma == 0.0 {
                of.sigma
            } else {
                t.sigma.into()
            };
            let k = (q / 2.0).min(of.field.voxel / 2.0);
            let mut feel = Feel {
                sigma: t.sigma,
                at: Vec::new(),
                sum: 0.0,
            };
            let (mut d, mut n) = (k, 0);
            while d <= 2.0 * q {
                if n % 4 == 0 {
                    feel.at.push(([d; 4], [0.0; 4]));
                }
                let w = gauss(p, -d * d / (2.0 * q * q));
                let last = feel.at.len() - 1;
                feel.at[last].0[n % 4] = d;
                feel.at[last].1[n % 4] = w;
                feel.sum += w;
                d += k;
                n += 1;
            }
            feels.push(feel);
        }
    }
    let away = of
        .other
        .filter(|_| terms.other_repulsion > 0.0)
        .map(|o| (o, Buckets::new(&o.at, 1.0, |v| !s.is_ripped(v))));
    let mut to = vec![[0f32; 4]; s.vertices()];
    each(s.threads, pieces(&mut to, PIECE), |(first, to)| {
        wide::run(ToImage {
            s,
            of,
            feels: &feels,
            first,
            to,
        });
        let Some((o, near)) = &away else {
            return;
        };
        for (i, d) in to.iter_mut().enumerate() {
            let v = first + i;
            if s.is_ripped(v) || of.refused[v] {
                continue;
            }
            let (at, normal) = (&s.at[v], three(&s.normal[v]));
            let mut sum = [0f32; 3];
            for &w in near.around(at) {
                let w = w as usize;
                let h = dot(less(at, &o.at[w]), three(&o.normal[w]));
                if h > 1.0 {
                    continue;
                }
                let h = 1.0 - f64::from(h).max(-40.0);
                let c = f64::from(terms.other_repulsion) * (h * h * h * h);
                for k in 0..3 {
                    sum[k] = (f64::from(sum[k]) + c * f64::from(normal[k])) as f32;
                }
            }
            for k in 0..3 {
                d[k] += sum[k];
            }
        }
    });
    // T:pull-image
    average(s, &mut to, of.averages);
    // T:pull-average
    let near = (terms.repulsion > 0.0).then(|| Buckets::new(&s.at, 1.0, |v| !s.is_ripped(v)));
    let mut odd: Vec<Vec<u32>> = vec![Vec::new(); s.vertices().div_ceil(PIECE)];
    let jobs = pieces(&mut to, PIECE).into_iter().zip(&mut odd);
    each(s.threads, jobs.collect(), |((first, to), odd)| {
        if let Some(near) = &near {
            for (i, d) in to.iter_mut().enumerate() {
                if !s.is_ripped(first + i) {
                    repel(s, first + i, near, terms.repulsion, d);
                }
            }
        }
        // T:pull-repel
        wide::run(ToSheet {
            s,
            terms,
            first,
            to,
            odd,
        });
    });
    for v in odd.into_iter().flatten() {
        let v = v as usize;
        let e = bend(p, s, v)?;
        sheet(s, v, terms, e, &mut to[v]);
    }
    Ok(to)
}

/// The pull towards the targets' intensities, of some vertices.
struct ToImage<'a, T> {
    s: &'a Shape,
    of: &'a Sources<'a, T>,
    feels: &'a [Feel],
    first: usize,
    to: &'a mut [Four],
}

impl<T: Voxel> Kernel for ToImage<'_, T> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let (volume, way) = (self.of.field.volume, self.of.field.way);
        for (i, to) in self.to.iter_mut().enumerate() {
            let v = self.first + i;
            let t = &self.of.targets[v];
            if self.s.is_ripped(v) || !(t.value >= 0.0) {
                continue;
            }
            let Some(feel) = self.feels.iter().find(|f| f.sigma == t.sigma) else {
                continue;
            };
            let p = three(&self.s.at[v]).map(f64::from);
            let n = three(&self.s.normal[v]).map(f64::from);
            // which way the image grows brighter: two means along the normal, outwards and inwards
            let (mut out, mut inside) = (0f64, 0f64);
            for (d, w) in &feel.at {
                let sides = eight(|l| if l < 4 { d[l % 4] } else { -d[l % 4] });
                let q = [
                    eight(|l| p[0] + sides[l] * n[0]),
                    eight(|l| p[1] + sides[l] * n[1]),
                    eight(|l| p[2] + sides[l] * n[2]),
                ];
                let v = volume.at_eight(&way.of_eight(&q));
                for l in 0..4 {
                    out += w[l] * v[l];
                    inside += w[l] * v[l + 4];
                }
            }
            let change = (out / feel.sum - inside / feel.sum) / 2.0;
            let sign = if change.abs() < f64::from(f32::EPSILON) || change < 0.0 {
                -1.0
            } else {
                1.0
            };
            let missed = (f64::from(t.value) - self.of.values[v]).clamp(-5.0, 5.0);
            let c = f64::from(self.of.terms.intensity) * missed * sign;
            for k in 0..3 {
                to[k] += (n[k] * c) as f32;
            }
        }
    }
}

/// `passes` means of each vertex's pull and those of its free neighbours that do not point against it.
fn average(s: &Shape, pulls: &mut Vec<Four>, passes: i32) {
    let mut next = pulls.clone();
    for _ in 0..passes {
        each(s.threads, pieces(&mut next, PIECE), |(first, to)| {
            for (i, to) in to.iter_mut().enumerate() {
                let v = first + i;
                if s.is_ripped(v) {
                    continue;
                }
                let d = pulls[v];
                let mut sum = [f64::from(d[0]), f64::from(d[1]), f64::from(d[2])];
                let mut n = 1f32;
                for &w in s.rings.within(v, 1) {
                    let w = w as usize;
                    let e = pulls[w];
                    if s.is_ripped(w) || dot(three(&d), three(&e)) < 0.0 {
                        continue;
                    }
                    for k in 0..3 {
                        sum[k] += f64::from(e[k]);
                    }
                    n += 1.0;
                }
                for k in 0..3 {
                    to[k] = (sum[k] / f64::from(n)) as f32;
                }
            }
        });
        std::mem::swap(pulls, &mut next);
    }
}

/// The push away from the vertices close by that are none of the first two rings.
#[inline(always)]
fn repel(s: &Shape, v: usize, near: &Buckets, weight: f32, d: &mut Four) {
    let p = &s.at[v];
    let mut sum = [0f32; 3];
    let mut n = 0;
    for &w in near.around(p) {
        if w as usize == v || is_known(s, v, w) {
            continue;
        }
        let e = less(p, &s.at[w as usize]);
        let (l, r) = repelled(e);
        let c = 4.0 / f64::from(r * r * r * r * r * r * r);
        let l = if l < f32::EPSILON { 1.0 } else { l };
        for k in 0..3 {
            sum[k] = (f64::from(sum[k]) + c * f64::from(e[k] / l)) as f32;
        }
        n += 1;
    }
    if n > 0 {
        let c = f64::from(weight) / f64::from(n);
        for k in 0..3 {
            d[k] += (c * f64::from(sum[k])) as f32;
        }
    }
}

/// Whether vertex `w` is in the first two rings of `v`.
#[inline(always)]
fn is_known(s: &Shape, v: usize, w: u32) -> bool {
    // (without a way out: a list of a dozen is one or two operations)
    s.rings
        .within(v, 2)
        .iter()
        .fold(false, |a, &k| a | (k == w))
}

/// The springs along the normal and beside it, and between them the bend `e`, of one vertex.
fn sheet(s: &Shape, v: usize, terms: &Terms, e: f32, d: &mut Four) {
    let normal = three(&s.normal[v]);
    let mut m = [0f32; 3];
    let mut count = 0;
    for &w in s.rings.within(v, 1) {
        if !s.is_ripped(w as usize) {
            let e = less(&s.at[w as usize], &s.at[v]);
            for k in 0..3 {
                m[k] += e[k];
            }
            count += 1;
        }
    }
    if count > 0 {
        m = m.map(|c| c / count as f32);
    }
    let c = dot(m, normal);
    for k in 0..3 {
        d[k] += (f64::from(terms.normal_spring) * f64::from(c) * f64::from(normal[k])) as f32;
    }
    for k in 0..3 {
        d[k] += terms.curvature * e * normal[k];
    }
    for k in 0..3 {
        d[k] += terms.tangential_spring * (m[k] - c * normal[k]);
    }
}

/// How far a vertex lies under the smooth sheet through its two rings: the constant of a fitted paraboloid, FreeSurfer's way for the
/// vertices whose fit is no ordinary one.
fn bend(p: &mut Process, s: &Shape, v: usize) -> Result<f32, Stop> {
    let normal = three(&s.normal[v]);
    let [e1, e2] = s.tangent_plane(v);
    let ring = s.rings.within(v, 2);
    let n = ring.len() as i32;
    let mut rows = Matrix::zeros(n, 5, MATRIX_REAL);
    let mut heights = Matrix::zeros(n, 1, MATRIX_REAL);
    for (i, &w) in ring.iter().enumerate() {
        let e = less(&s.at[w as usize], &s.at[v]);
        let (h, x, y) = (dot(e, normal), dot(e1, e), dot(e2, e));
        for (k, c) in [x * x, y * y, x, y, 1.0].into_iter().enumerate() {
            rows.set(i as i32 + 1, k as i32 + 1, c);
        }
        heights.set(i as i32 + 1, 1, h);
    }
    if n == 0 {
        return Ok(0.0);
    }
    let Returned::New(inverse) = p.matrix_pseudo_inverse(&rows, None)? else {
        return Ok(0.0);
    };
    Ok(
        match p.matrix_multiply(Some(&inverse), Some(&heights), None)? {
            Returned::New(fit) => fit.at(5, 1),
            _ => 0.0,
        },
    )
}

/// What holds the sheet together, of some vertices: their first rings' middle and the paraboloid through their two rings.
struct ToSheet<'a> {
    s: &'a Shape,
    terms: &'a Terms,
    first: usize,
    to: &'a mut [Four],
    /// The vertices left out, whose fit is no ordinary one.
    odd: &'a mut Vec<u32>,
}

/// The most neighbours in two rings that are worked on side by side; a vertex with more is fitted on its own.
const MOST: usize = 48;

#[inline(always)]
fn many(f: impl Fn(usize) -> f32) -> Many {
    let mut r = [0f32; LANES];
    for (l, r) in r.iter_mut().enumerate() {
        *r = f(l);
    }
    Many(r)
}

#[inline(always)]
fn dots(a: &Triple<Many>, b: &Triple<Many>) -> Many {
    a[0].mul(b[0]).add(a[1].mul(b[1])).add(a[2].mul(b[2]))
}

const ZERO: Many = Many([0.0; LANES]);

impl Kernel for ToSheet<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let s = self.s;
        let mut fetched = [[0f32; 4]; MOST * LANES];
        let mut offsets = [[ZERO; 3]; MOST];
        // (1 for a neighbour, 1 for a free one of the first ring)
        let mut there = [ZERO; MOST];
        let mut spring = [ZERO; MOST];
        for (b, to) in self.to.chunks_mut(LANES).enumerate() {
            let first = self.first + b * LANES;
            let mut free = [false; LANES];
            let mut rows = 0;
            for l in 0..to.len() {
                let v = first + l;
                let n = s.rings.within(v, 2).len();
                if !s.is_ripped(v) {
                    if n > MOST || n < 5 {
                        self.odd.push(v as u32);
                    } else {
                        free[l] = true;
                        rows = rows.max(n);
                    }
                }
            }
            if rows == 0 {
                continue;
            }
            let own = |l: usize| first + l.min(to.len() - 1);
            for l in 0..LANES {
                let v = own(l);
                let [near, all, _] = s.rings.counts(v).map(usize::from);
                let all = if free[l] { all } else { 0 };
                let ring = &s.rings.within(v, 2)[..all];
                for r in 0..rows {
                    let i = r * LANES + l;
                    match ring.get(r) {
                        Some(&w) => {
                            fetched[i] = s.at[w as usize];
                            there[r].0[l] = 1.0;
                            let pulls = r < near && !s.is_ripped(w as usize);
                            spring[r].0[l] = f32::from(u8::from(pulls));
                        }
                        None => {
                            fetched[i] = s.at[v];
                            there[r].0[l] = 0.0;
                            spring[r].0[l] = 0.0;
                        }
                    }
                }
            }
            let of = |list: &[Four], k: usize| many(|l| list[own(l)][k]);
            let p = [of(&s.at, 0), of(&s.at, 1), of(&s.at, 2)];
            let n = [of(&s.normal, 0), of(&s.normal, 1), of(&s.normal, 2)];
            for (offsets, fetched) in offsets[..rows].iter_mut().zip(fetched.chunks(LANES)) {
                let q = [
                    many(|l| fetched[l][0]),
                    many(|l| fetched[l][1]),
                    many(|l| fetched[l][2]),
                ];
                *offsets = lanes::less(q, p);
            }
            // the first ring's middle
            let mut m = [ZERO; 3];
            let mut count = ZERO;
            for (e, on) in offsets[..rows].iter().zip(&spring) {
                m = [
                    m[0].add(e[0].mul(*on)),
                    m[1].add(e[1].mul(*on)),
                    m[2].add(e[2].mul(*on)),
                ];
                count = count.add(*on);
            }
            let count = count.or_one();
            let m = [m[0].div(count), m[1].div(count), m[2].div(count)];
            let c = dots(&m, &n);
            // the fit: heights over the tangent plane
            let [e1, e2] = lanes::tangents(n);
            let mut sums = Squares([ZERO; 13]);
            let mut fits = [[ZERO; 4]; MOST];
            for ((e, on), fit) in offsets[..rows].iter().zip(&there).zip(&mut fits) {
                let (h, x, y) = (dots(e, &n), dots(&e1, e), dots(&e2, e));
                sums.add(x, y, *on);
                *fit = [x, y, h, *on];
            }
            let (last, ordinary) = sums.last_row();
            let mut e = ZERO;
            for [x, y, h, on] in &fits[..rows] {
                let row = [x.mul(*x), y.mul(*y), *x, *y, *on];
                let mut c = ZERO;
                for k in 0..5 {
                    c = c.add(last[k].mul(row[k]));
                }
                e = e.add(c.mul(*h));
            }
            let along = c.0;
            for l in 0..to.len() {
                if !free[l] {
                    continue;
                }
                if !ordinary[l] {
                    self.odd.push((first + l) as u32);
                    continue;
                }
                let c = f64::from(self.terms.normal_spring) * f64::from(along[l]);
                for k in 0..3 {
                    let normal = n[k].0[l];
                    let d = &mut to[l][k];
                    *d += (c * f64::from(normal)) as f32;
                    *d += self.terms.curvature * e.0[l] * normal;
                    *d += self.terms.tangential_spring * (m[k].0[l] - along[l] * normal);
                }
            }
        }
    }
}

/// The sums of a fit's products, `XᵀX` for rows `(x², y², x, y, 1)`: the thirteen different ones.
struct Squares([Many; 13]);

impl Squares {
    /// A row more; `on`: 1 where there is one.
    #[inline(always)]
    fn add(&mut self, x: Many, y: Many, on: Many) {
        let (a, b) = (x.mul(x), y.mul(y));
        let row = [
            a.mul(a),
            a.mul(b),
            a.mul(x),
            a.mul(y),
            a,
            b.mul(b),
            b.mul(x),
            b.mul(y),
            b,
            x.mul(y),
            x,
            y,
            on,
        ];
        for (s, r) in self.0.iter_mut().zip(row) {
            *s = s.add(r);
        }
    }

    /// The last row of the inverse, by LINPACK's factorization as VNL computes it in single precision (`larmorx_core::vnl_qr`), and for
    /// which of the sixteen it is that: not where a pivot is so small that another inverse might be asked for.
    #[inline(always)]
    fn last_row(&self) -> ([Many; 5], [bool; LANES]) {
        let [aa, ab, ax, ay, a, bb, bx, by, b, xy, x, y, n] = self.0;
        // the columns (x·x is a, y·y is b)
        let mut q = [
            [aa, ab, ax, ay, a],
            [ab, bb, bx, by, b],
            [ax, bx, a, xy, x],
            [ay, by, xy, b, y],
            [a, b, x, y, n],
        ];
        let mut ordinary = [true; LANES];
        let mut heads = [ZERO; 5];
        for l in 0..4 {
            let long = norm(&q[l][l..]);
            let first = q[l][l];
            let long = many(|i| {
                if first.0[i] < 0.0 {
                    -long.0[i]
                } else {
                    long.0[i]
                }
            });
            let by = many(|i| 1.0 / long.0[i]);
            for r in l..5 {
                q[l][r] = q[l][r].mul(by);
            }
            let head = many(|i| q[l][l].0[i] + 1.0);
            q[l][l] = head;
            heads[l] = head;
            let own = q[l];
            for column in &mut q[l + 1..] {
                reflect(&own, l, column);
            }
            q[l][l] = many(|i| -long.0[i]);
            for i in 0..LANES {
                ordinary[i] &= long.0[i].abs() > 1e-3 && long.0[i].abs() < 1e6;
            }
        }
        for i in 0..LANES {
            ordinary[i] &= q[4][4].0[i].abs() > 1e-3;
        }
        // each column of the identity through the reflections: its last number over the last pivot
        let last = [0, 1, 2, 3, 4].map(|c| {
            let mut y = [ZERO; 5];
            y[c] = Many([1.0; LANES]);
            for l in 0..4 {
                let mut own = q[l];
                own[l] = heads[l];
                reflect(&own, l, &mut y);
            }
            y[4].div(q[4][4])
        });
        (last, ordinary)
    }
}

/// A column less its part along a reflection's vector `own`, from place `l` on.
#[inline(always)]
fn reflect(own: &[Many; 5], l: usize, column: &mut [Many; 5]) {
    let mut sum = ZERO;
    for r in l..5 {
        sum = sum.add(own[r].mul(column[r]));
    }
    let t = many(|i| -sum.0[i] / own[l].0[i]);
    for r in l..5 {
        column[r] = t.mul(own[r]).add(column[r]);
    }
}

/// The length of a column, by the BLAS's scaled sum of squares.
#[inline(always)]
fn norm(x: &[Many]) -> Many {
    let mut scale = ZERO;
    let mut sum = Many([1.0; LANES]);
    for x in x {
        let size = many(|i| x.0[i].abs());
        let larger = many(|i| if scale.0[i] < size.0[i] { 1.0 } else { 0.0 });
        let r = many(|i| {
            let (a, b) = if larger.0[i] == 1.0 {
                (scale.0[i], size.0[i])
            } else {
                (size.0[i], scale.0[i])
            };
            // (nothing over nothing: a number that is 0 adds nothing)
            if b == 0.0 { 0.0 } else { a / b }
        });
        let square = r.mul(r);
        sum = many(|i| {
            if larger.0[i] == 1.0 {
                square.0[i] * sum.0[i] + 1.0
            } else {
                sum.0[i] + square.0[i]
            }
        });
        scale = many(|i| {
            if larger.0[i] == 1.0 {
                size.0[i]
            } else {
                scale.0[i]
            }
        });
    }
    many(|i| (f64::from(sum.0[i]).sqrt() * f64::from(scale.0[i])) as f32)
}

/// How far the surface is from its targets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Errors {
    /// The root of the mean square of the intensities missed.
    pub rms: f64,
    /// Every counted term, weighed.
    pub sum: f64,
}

/// The errors where the surface is now; `values`: the volume at its vertices.
pub(crate) fn errors<T: Voxel>(
    s: &Shape,
    field: &Field<T>,
    terms: &Terms,
    targets: &[Target],
    first_area: f32,
    values: &mut Vec<f64>,
) -> Errors {
    let n = s.vertices();
    let near = (terms.repulsion > 0.0).then(|| {
        // cubes as wide as the neighbours in use are far, on average
        let mut parts = vec![(0f64, 0usize, f32::INFINITY); n.div_ceil(PIECE)];
        each(
            s.threads,
            parts.iter_mut().enumerate().collect(),
            |(k, part)| {
                let vertices = k * PIECE..((k + 1) * PIECE).min(n);
                *part = wide::run(Reaches { s, vertices });
            },
        );
        let mut sum: f64 = parts.iter().map(|p| p.0).sum();
        let count: usize = parts.iter().map(|p| p.1).sum();
        let least = parts.iter().fold(f32::INFINITY, |a, p| a.min(p.2));
        // (numbers of 24 bits: when the smallest is large enough no sum of 53 bits is ever rounded, and every order gives the same)
        if f64::from(least) < sum * 2f64.powi(-28) {
            sum = (0..n)
                .filter(|&v| !s.is_ripped(v))
                .flat_map(|v| s.rings.within(v, 2).iter().map(move |&w| (v, w)))
                .fold(0.0, |sum, (v, w)| {
                    let e = less(&s.at[w as usize], &s.at[v]);
                    sum + f64::from((e[2] * e[2] + (e[0] * e[0] + e[1] * e[1])).sqrt())
                });
        }
        let width = (sum / count as f64) as f32;
        Buckets::new(&s.at, width, |v| !s.is_ripped(v))
    });
    let scale = f64::from(first_area / s.totals.area);
    // each vertex's part of the three sums
    let mut parts = vec![[0f64; 3]; n];
    values.resize(n, 0.0);
    let jobs = pieces(&mut parts, PIECE)
        .into_iter()
        .zip(pieces(values, PIECE));
    each(
        s.threads,
        jobs.collect(),
        |((first, parts), (_, values))| {
            if let Some(near) = &near {
                for (i, part) in parts.iter_mut().enumerate() {
                    let v = first + i;
                    if s.is_ripped(v) {
                        continue;
                    }
                    let p = &s.at[v];
                    for &w in near.around(p) {
                        if w as usize == v || is_known(s, v, w) {
                            continue;
                        }
                        let (_, r) = repelled(less(p, &s.at[w as usize]));
                        let r = r * r * r;
                        part[0] += 1.0 / f64::from(r * r);
                    }
                }
            }
            wide::run(Missed {
                s,
                field,
                targets,
                scale,
                first,
                parts,
                values,
            });
        },
    );
    let mut sums = [0f64; 3];
    for part in &parts {
        for k in 0..3 {
            sums[k] += part[k];
        }
    }
    let n = (0..n)
        .filter(|&v| !s.is_ripped(v) && targets[v].value >= 0.0)
        .count();
    let [r, spring, missed] = sums;
    Errors {
        rms: (missed / n as f64).sqrt(),
        sum: (f64::from(terms.repulsion) * r + f64::from(terms.tangential_spring) * spring)
            + f64::from(terms.intensity) * missed,
    }
}

/// The distances from some vertices to those of their two rings: their sum and number, and the smallest above 0.
struct Reaches<'a> {
    s: &'a Shape,
    vertices: std::ops::Range<usize>,
}

impl Kernel for Reaches<'_> {
    type Out = (f64, usize, f32);
    #[inline(always)]
    fn run<const BYTES: usize>(self) -> (f64, usize, f32) {
        let mut count = 0;
        let mut sum = [0f64; LANES];
        let mut least = Many([f32::INFINITY; LANES]);
        for v in self.vertices {
            if self.s.is_ripped(v) {
                continue;
            }
            let p = self.s.at[v];
            let ring = self.s.rings.within(v, 2);
            count += ring.len();
            for ring in ring.chunks(LANES) {
                // (the places left over: the vertex itself, a distance of 0)
                let mut fetched = [p; LANES];
                for (to, &w) in fetched.iter_mut().zip(ring) {
                    *to = self.s.at[w as usize];
                }
                let e = [
                    many(|l| fetched[l][0] - p[0]),
                    many(|l| fetched[l][1] - p[1]),
                    many(|l| fetched[l][2] - p[2]),
                ];
                let far = e[2]
                    .mul(e[2])
                    .add(e[0].mul(e[0]).add(e[1].mul(e[1])))
                    .sqrt();
                for l in 0..LANES {
                    sum[l] += f64::from(far.0[l]);
                }
                least = many(|l| {
                    let f = if far.0[l] > 0.0 {
                        far.0[l]
                    } else {
                        f32::INFINITY
                    };
                    if f < least.0[l] { f } else { least.0[l] }
                });
            }
        }
        let least = least.0.iter().fold(f32::INFINITY, |a, b| a.min(*b));
        (sum.iter().sum(), count, least)
    }
}

/// The springs' and the targets' part of the errors, of some vertices.
struct Missed<'a, T> {
    s: &'a Shape,
    field: &'a Field<'a, T>,
    targets: &'a [Target],
    scale: f64,
    first: usize,
    parts: &'a mut [[f64; 3]],
    values: &'a mut [f64],
}

impl<T: Voxel> Kernel for Missed<'_, T> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let s = self.s;
        for (b, (parts, values)) in self
            .parts
            .chunks_mut(8)
            .zip(self.values.chunks_mut(8))
            .enumerate()
        {
            let first = self.first + b * 8;
            let own = |l: usize| s.at[first + l.min(values.len() - 1)];
            let q = [
                eight(|l| own(l)[0].into()),
                eight(|l| own(l)[1].into()),
                eight(|l| own(l)[2].into()),
            ];
            let here = self.field.volume.at_eight(&self.field.way.of_eight(&q));
            for l in 0..values.len() {
                values[l] = here[l];
                let t = self.targets[first + l].value;
                if !s.is_ripped(first + l) && t >= 0.0 {
                    let d = f64::from(t) - here[l];
                    parts[l][2] = d * d;
                }
            }
        }
        // the first ring's offsets beside the normal
        let mut fetched = [[0f32; 4]; LANES];
        for (i, part) in self.parts.iter_mut().enumerate() {
            let v = self.first + i;
            if s.is_ripped(v) {
                continue;
            }
            let (p, n) = (s.at[v], s.normal[v]);
            let mut sum = 0f64;
            for ring in s.rings.within(v, 1).chunks(LANES) {
                for (to, &w) in fetched.iter_mut().zip(ring) {
                    *to = s.at[w as usize];
                }
                let e = [
                    many(|l| fetched[l][0] - p[0]),
                    many(|l| fetched[l][1] - p[1]),
                    many(|l| fetched[l][2] - p[2]),
                ];
                let n = [
                    Many([n[0]; LANES]),
                    Many([n[1]; LANES]),
                    Many([n[2]; LANES]),
                ];
                let c = dots(&e, &n);
                let e = [
                    e[0].sub(c.mul(n[0])),
                    e[1].sub(c.mul(n[1])),
                    e[2].sub(c.mul(n[2])),
                ];
                let square = dots(&e, &e);
                for l in 0..ring.len() {
                    sum += f64::from(square.0[l]);
                }
            }
            part[1] = self.scale * sum;
        }
    }
}

/// The unit normals of a surface at the positions `at`, each vertex's faces' added up (`specs/freesurfer-surfio.md` §97).
pub(crate) fn normals(s: &Shape, at: &[Four]) -> Vec<Four> {
    let unit = |a: &Four, b: &Four| {
        let e = less(a, b);
        let l = dot(e, e).sqrt();
        if l > 0.0 { e.map(|c| c / l) } else { e }
    };
    let faces = s.mesh.faces();
    (0..at.len())
        .map(|v| {
            let mut n = [0f32; 3];
            for c in s.mesh.corners().of(v) {
                let (f, k) = (faces[c.face()], c.place());
                let corner = |i: usize| &at[f[i % 3] as usize];
                let (a, b) = (
                    unit(corner(k), corner(k + 2)),
                    unit(corner(k + 1), corner(k)),
                );
                n[0] += a[1] * b[2] - b[1] * a[2];
                n[1] += a[2] * b[0] - b[2] * a[0];
                n[2] += a[0] * b[1] - b[0] * a[1];
            }
            let l = (n[2] * n[2] + (n[0] * n[0] + n[1] * n[1])).sqrt();
            if l > 0.0 {
                n = n.map(|c| c / l);
            }
            [n[0], n[1], n[2], 0.0]
        })
        .collect()
}
