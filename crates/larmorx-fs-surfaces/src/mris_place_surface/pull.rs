// SPDX-License-Identifier: Apache-2.0
//! What moves a vertex (`specs/freesurfer-mris-place-surface.md` §8.5) and how far the surface is from where it shall be (§8.7).

// (the lanes' loops go by the lanes' numbers: that is what the compiler makes one operation of)
#![allow(clippy::needless_range_loop)]

use larmorx_core::wide::{self, Kernel};
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::{Process, Stop, sse};
use larmorx_fs_surf::lanes::{self, LANES, Many, Number};
use larmorx_fs_surf::mesh::Order;
use larmorx_fs_surf::shape::{Four, Shape};
use larmorx_fs_surf::threads::{each, filled, filled_by, pieces};

use super::buckets::Buckets;
use super::edges::{self, Edges};
use super::grid::{Grid, Voxel, Way, eight, gauss};
use super::packs::{MOST, Packs, ZERO, dots, fetch, fetch_own, many};
use super::points::Points;
use super::targets::Target;

/// The weights of one placement, each surface's own repulsion decided.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Terms {
    pub intensity: f32,
    /// Towards the targets' places.
    pub location: f32,
    pub curvature: f32,
    /// Towards the neighbours' mean, the springs with a resting length, the hinges between faces.
    pub spring: f32,
    pub stretch: f32,
    pub hinge: f32,
    pub tangential_spring: f32,
    pub normal_spring: f32,
    pub repulsion: f32,
    pub other_repulsion: f32,
    /// The longest way a step takes towards a target's place, mm.
    pub longest: f64,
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
    /// The three voxel sizes of the volume the surface's file names, together.
    pub across: f64,
    /// Whether the errors find a vertex's neighbours only as far as FreeSurfer's table reaches (FS-910).
    pub bounded: bool,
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
    pub packs: &'a Packs,
    /// The first rings, where pulls are averaged.
    pub rings: Option<&'a Rings>,
    /// Where the surface is now, as [`errors`] left it.
    pub stand: &'a Stand,
    pub terms: &'a Terms,
    pub targets: &'a [Target],
    /// The scale's smoothing, for a target that has none of its own.
    pub sigma: f64,
    /// The surface's area when the scale began.
    pub first_area: f32,
    pub other: Option<&'a (&'a Other, Buckets)>,
    /// The vertices a face held back at their last step.
    pub refused: &'a [bool],
    pub averages: i32,
    /// The surface's edges and their mean length, when a force of theirs is asked for; the step's number.
    pub edges: Option<&'a (Edges, f32)>,
    pub step: i32,
    /// The points the surface shall pass through, given to its vertices as it stands now.
    pub points: Option<&'a Points>,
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
    let pulled = if terms.intensity == 0.0 {
        &[]
    } else {
        of.targets
    };
    for (v, t) in pulled.iter().enumerate() {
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
    let away = of.other.filter(|_| terms.other_repulsion > 0.0);
    let mut to = vec![[0f32; 4]; s.vertices()];
    each(s.threads, pieces(&mut to, PIECE), |(first, to)| {
        if terms.location != 0.0 {
            for (i, d) in to.iter_mut().enumerate() {
                if !s.is_ripped(first + i) {
                    let to = &of.targets[first + i].at;
                    *d = towards(&s.at[first + i], to, terms.location.into(), terms.longest);
                }
            }
        }
        if !feels.is_empty() {
            wide::run(ToImage {
                s,
                of,
                feels: &feels,
                first,
                to,
            });
        }
        let Some((o, near)) = away else {
            return;
        };
        for (i, d) in to.iter_mut().enumerate() {
            let v = first + i;
            if s.is_ripped(v) || of.refused[v] {
                continue;
            }
            let (at, normal) = (&s.at[v], three(&s.normal[v]));
            let mut sum = [0f32; 3];
            for w in near.around(at) {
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
    if let Some(points) = of.points {
        points.pull(s, false, &mut to);
    }
    // T:pull-image
    if let Some(rings) = of.rings {
        rings.average(&mut to, of.averages, s.threads);
    }
    each(s.threads, pieces(&mut to, PIECE), |(first, to)| {
        for (i, d) in to.iter_mut().enumerate() {
            d[3] = f32::from(u8::from(!s.is_ripped(first + i)));
        }
    });
    if terms.spring != 0.0 {
        draw_together(
            s,
            terms.spring,
            (of.first_area / s.totals.area).sqrt(),
            &mut to,
        );
    }
    if let Some((edges, resting)) = of.edges {
        if terms.stretch > 0.0 {
            let cost = edges.stretch(p, s, *resting, terms.stretch, &mut to);
            let what = format!(
                "spring_nzr cost L0={}, ",
                super::text("%g", (*resting).into())
            );
            edges::tell(p, of.step, &what, terms.stretch, cost);
        }
        if terms.hinge > 0.0 {
            let cost = edges.open(p, s, terms.hinge, &mut to);
            edges::tell(p, of.step, "hinge cost ", terms.hinge, cost);
        }
    }
    // T:pull-average
    let near =
        (terms.repulsion > 0.0).then(|| Buckets::new(&s.at, 1.0, |v| !s.is_ripped(v), s.threads));
    let sheet_weights = [
        terms.curvature,
        terms.normal_spring,
        terms.tangential_spring,
    ];
    let is_sheet = sheet_weights.iter().any(|w| *w != 0.0);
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
        if !is_sheet {
            return;
        }
        wide::run(ToSheet {
            s,
            packs: of.packs,
            places: &of.stand.places,
            terms,
            first,
            to,
            odd,
        });
    });
    if !is_sheet {
        return Ok(to);
    }
    for v in odd
        .into_iter()
        .flatten()
        .chain(of.packs.apart.iter().copied())
    {
        let v = v as usize;
        let e = bend(p, s, v)?;
        sheet(s, v, terms, e, &mut to[v]);
    }
    Ok(to)
}

/// The pull of every free vertex towards the middle of its free neighbours.
fn draw_together(s: &Shape, weight: f32, scale: f32, pulls: &mut [Four]) {
    for (v, d) in pulls.iter_mut().enumerate() {
        if s.is_ripped(v) {
            continue;
        }
        let (mut sum, mut n) = ([0f32; 3], 0f32);
        for &w in s.rings.within(v, 1) {
            if !s.is_ripped(w as usize) {
                let e = less(&s.at[w as usize], &s.at[v]);
                for k in 0..3 {
                    sum[k] += e[k];
                }
                n += 1.0;
            }
        }
        if n > 0.0 {
            for k in 0..3 {
                d[k] += weight * (scale * sum[k] / n);
            }
        }
    }
}

/// The pull towards a target's place, the whole way when it is short.
pub(crate) fn towards(from: &Four, to: &[f32; 3], weight: f64, longest: f64) -> Four {
    let d: [f32; 3] = std::array::from_fn(|k| to[k] - from[k]);
    let mut d = d.map(f64::from);
    let long = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    if long > longest {
        d = d.map(|c| c / long * longest);
    }
    let [x, y, z] = d.map(|c| (weight * c) as f32);
    [x, y, z, 0.0]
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
            if self.s.is_ripped(v) || t.value < 0.0 {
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
            let missed = (f64::from(t.value) - self.of.stand.values[v]).clamp(-5.0, 5.0);
            let c = f64::from(self.of.terms.intensity) * missed * sign;
            for k in 0..3 {
                to[k] += (n[k] * c) as f32;
            }
        }
    }
}

/// The free vertices' free neighbours, all numbered by an order that keeps neighbours together, for the averages of the pulls.
pub(crate) struct Rings {
    order: Order,
    first: Vec<u32>,
    near: Vec<u32>,
}

impl Rings {
    pub fn new(s: &Shape, order: Order) -> Rings {
        // (each piece's list by itself, then one after the other)
        let (old_of, new_of) = (order.old_of(), order.new_of());
        let mut lists = vec![(Vec::new(), Vec::new()); old_of.len().div_ceil(PIECE)];
        each(s.threads, pieces(&mut lists, 1), |(k, to)| {
            let (count, near) = &mut to[0];
            for &v in old_of[k * PIECE..].iter().take(PIECE) {
                let before = near.len();
                if !s.is_ripped(v as usize) {
                    let ring = s.rings.within(v as usize, 1).iter();
                    let free = ring.filter(|&&w| !s.is_ripped(w as usize));
                    near.extend(free.map(|&w| new_of[w as usize]));
                }
                count.push((near.len() - before) as u32);
            }
        });
        let mut first = Vec::with_capacity(old_of.len() + 1);
        first.push(0u32);
        let mut near = Vec::with_capacity(lists.iter().map(|l| l.1.len()).sum());
        for (count, list) in &lists {
            for n in count {
                first.push(first[first.len() - 1] + n);
            }
            near.extend_from_slice(list);
        }
        Rings { order, first, near }
    }

    /// `passes` means of each free vertex's pull and those of its free neighbours that do not point against it.
    fn average(&self, pulls: &mut [Four], passes: i32, threads: usize) {
        if passes <= 0 {
            return;
        }
        let (old_of, new_of) = (self.order.old_of(), self.order.new_of());
        let n = pulls.len();
        // (the fourth number counts what was added up)
        let mut now = filled_by(threads, n, PIECE, |v| {
            let d = pulls[old_of[v] as usize];
            [d[0], d[1], d[2], 1.0]
        });
        let mut next = vec![[0f32; 4]; n];
        for _ in 0..passes {
            each(threads, pieces(&mut next, PIECE), |(first, to)| {
                wide::run(Mean {
                    rings: self,
                    pulls: &now,
                    first,
                    to,
                });
            });
            std::mem::swap(&mut now, &mut next);
        }
        each(threads, pieces(pulls, PIECE), |(first, to)| {
            for (to, &v) in to.iter_mut().zip(&new_of[first..]) {
                *to = now[v as usize];
            }
        });
    }
}

/// The means of some vertices, one by one: a vertex's four numbers are one operation, and nothing has to be turned round.
struct Mean<'a> {
    rings: &'a Rings,
    pulls: &'a [Four],
    first: usize,
    to: &'a mut [Four],
}

impl Kernel for Mean<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let starts = &self.rings.first[self.first..][..=self.to.len()];
        for ((to, own), at) in self
            .to
            .iter_mut()
            .zip(&self.pulls[self.first..])
            .zip(starts.windows(2))
        {
            let mut sum = [0f64; 4];
            for k in 0..4 {
                sum[k] = f64::from(own[k]);
            }
            for &w in &self.rings.near[at[0] as usize..at[1] as usize] {
                let e = &self.pulls[w as usize];
                let mut along = [0f32; 4];
                for k in 0..4 {
                    along[k] = own[k] * e[k];
                }
                // (a number that is none does not point against it)
                let on = if (along[0] + along[1]) + along[2] < 0.0 {
                    0.0
                } else {
                    1.0
                };
                let mut part = [0f32; 4];
                for k in 0..4 {
                    part[k] = e[k] * on;
                }
                for k in 0..4 {
                    sum[k] += f64::from(part[k]);
                }
            }
            let mut mean = [0f64; 4];
            for k in 0..4 {
                mean[k] = sum[k] / sum[3];
            }
            for k in 0..4 {
                to[k] = mean[k] as f32;
            }
        }
    }
}

/// The push away from the vertices close by that are none of the first two rings.
#[inline(always)]
fn repel(s: &Shape, v: usize, near: &Buckets, weight: f32, d: &mut Four) {
    let p = &s.at[v];
    let mut sum = [0f32; 3];
    let mut n = 0;
    for w in near.around(p) {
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

/// How many rings of neighbours are in use: two, or one (`--fit`).
fn in_use(s: &Shape) -> u8 {
    if s.hops < 2 { 1 } else { 2 }
}

/// Whether vertex `w` is among the neighbours of `v` in use.
#[inline(always)]
fn is_known(s: &Shape, v: usize, w: u32) -> bool {
    // (without a way out: a list of a dozen is one or two operations)
    s.rings
        .within(v, in_use(s))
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
    packs: &'a Packs,
    /// The vertices' places; the fourth number: 1 for a free one.
    places: &'a [Four],
    terms: &'a Terms,
    first: usize,
    to: &'a mut [Four],
    /// The vertices left out, whose fit is no ordinary one.
    odd: &'a mut Vec<u32>,
}

impl Kernel for ToSheet<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let packs = &self.packs.packs[self.first / LANES..];
        let mut fits = [[ZERO; 4]; MOST];
        for ((b, to), pack) in self.to.chunks_mut(LANES).enumerate().zip(packs) {
            if pack.rows == 0 {
                continue;
            }
            let first = self.first + b * LANES;
            let [x, y, z, _] = fetch_own(self.places, first);
            let p = [x, y, z];
            let [x, y, z, _] = fetch_own(&self.s.normal, first);
            let n = [x, y, z];
            let [e1, e2] = lanes::tangents(n);
            // the first ring's middle, and the fit: heights over the tangent plane
            let (mut mx, mut my, mut mz) = (ZERO, ZERO, ZERO);
            let mut count = ZERO;
            let mut sums = Squares([ZERO; 13]);
            let near = usize::from(pack.near_rows);
            for (r, places) in self.packs.places(pack, pack.rows).iter().enumerate() {
                let [x, y, z, free] = fetch(self.places, places);
                let e = lanes::less([x, y, z], p);
                if r < near {
                    let on = many(|l| {
                        if (r as f32) < pack.near[l] {
                            free.0[l]
                        } else {
                            0.0
                        }
                    });
                    mx = mx.add(e[0].mul(on));
                    my = my.add(e[1].mul(on));
                    mz = mz.add(e[2].mul(on));
                    count = count.add(on);
                }
                let there = many(|l| if (r as f32) < pack.both[l] { 1.0 } else { 0.0 });
                let (h, x, y) = (dots(&e, &n), dots(&e1, &e), dots(&e2, &e));
                sums.add(x, y, there);
                fits[r] = [x, y, h, there];
            }
            let count = count.or_one();
            let m = [mx.div(count), my.div(count), mz.div(count)];
            let c = dots(&m, &n);
            let (last, ordinary) = sums.last_row();
            let [la, lb, lx, ly, lone] = last;
            let mut e = ZERO;
            for [x, y, h, there] in &fits[..usize::from(pack.rows)] {
                let c = ZERO
                    .add(la.mul(x.mul(*x)))
                    .add(lb.mul(y.mul(*y)))
                    .add(lx.mul(*x))
                    .add(ly.mul(*y))
                    .add(lone.mul(*there));
                e = e.add(c.mul(*h));
            }
            for (l, to) in to.iter_mut().enumerate() {
                if pack.both[l] == 0.0 {
                    continue;
                }
                if !ordinary[l] || pack.both[l] < 5.0 {
                    self.odd.push((first + l) as u32);
                    continue;
                }
                let along = f64::from(self.terms.normal_spring) * f64::from(c.0[l]);
                for k in 0..3 {
                    let normal = n[k].0[l];
                    let d = &mut to[k];
                    *d += (along * f64::from(normal)) as f32;
                    *d += self.terms.curvature * e.0[l] * normal;
                    *d += self.terms.tangential_spring * (m[k].0[l] - c.0[l] * normal);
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

/// What is known of the surface where it stands: the vertices' places, the fourth number 1 for a free one, and the volume there.
#[derive(Default)]
pub(crate) struct Stand {
    pub places: Vec<Four>,
    pub values: Vec<f64>,
    /// How many neighbours the free vertices have together, and how many free vertices have a target: the same as long as nothing else stays.
    pub counts: Option<[usize; 2]>,
    /// FreeSurfer's table did not reach to a free vertex (FS-910).
    pub beyond: bool,
}

/// The errors where the surface is now, and what the next pull takes from there.
pub(crate) fn errors<T: Voxel>(
    s: &Shape,
    packs: &Packs,
    field: &Field<T>,
    terms: &Terms,
    targets: &[Target],
    first_area: f32,
    stand: &mut Stand,
) -> Errors {
    let n = s.vertices();
    let Stand {
        places,
        values,
        counts,
        beyond,
    } = stand;
    let [neighbours, aimed] = *counts.get_or_insert_with(|| {
        let mut some = vec![[0usize; 2]; n.div_ceil(PIECE)];
        each(s.threads, pieces(&mut some, 1), |(k, to)| {
            for v in (k * PIECE..n.min((k + 1) * PIECE)).filter(|&v| !s.is_ripped(v)) {
                to[0][0] += s.rings.within(v, in_use(s)).len();
                to[0][1] += usize::from(targets[v].value >= 0.0);
            }
        });
        some.iter().fold([0; 2], |a, b| [a[0] + b[0], a[1] + b[1]])
    });
    places.resize(n, [0.0; 4]);
    values.resize(n, 0.0);
    let scale = f64::from(first_area / s.totals.area);
    // each vertex's part of the three sums, and the distances to the two rings
    let mut parts = vec![[0f64; 3]; n];
    let mut reaches = vec![(0f64, f32::INFINITY); n.div_ceil(PIECE)];
    each(s.threads, pieces(places, PIECE), |(first, places)| {
        for (i, (to, p)) in places.iter_mut().zip(&s.at[first..]).enumerate() {
            *to = [
                p[0],
                p[1],
                p[2],
                f32::from(u8::from(!s.is_ripped(first + i))),
            ];
        }
    });
    let jobs = pieces(&mut parts, PIECE)
        .into_iter()
        .zip(pieces(values, PIECE))
        .zip(&mut reaches);
    each(
        s.threads,
        jobs.collect(),
        |(((first, parts), (_, values)), reach)| {
            *reach = wide::run(Missed {
                s,
                packs,
                places,
                field,
                targets,
                scale,
                first,
                parts,
                values,
            });
        },
    );
    for &v in &packs.apart {
        let v = v as usize;
        let (mut sum, mut far, mut least) = (0f64, 0f64, f32::INFINITY);
        for (i, &w) in s.rings.within(v, in_use(s)).iter().enumerate() {
            let e = less(&s.at[w as usize], &s.at[v]);
            far += f64::from(length(e));
            least = least.min(length(e));
            if i < s.rings.within(v, 1).len() {
                sum += f64::from(beside(e, three(&s.normal[v])));
            }
        }
        parts[v][1] = scale * sum;
        let own = &mut reaches[v / PIECE];
        *own = (own.0 + far, own.1.min(least));
    }
    // T:er-missed
    if terms.repulsion > 0.0 {
        let mut sum: f64 = reaches.iter().map(|r| r.0).sum();
        let least = reaches.iter().fold(f32::INFINITY, |a, r| a.min(r.1));
        // T:er-sums
        // (numbers of 24 bits: when the smallest is large enough no sum of 53 bits is ever rounded, and every order gives the same. Else
        // the pieces one after the other: whole where that holds of a piece and nothing is lost when it is added, number by number elsewhere)
        let enough = sum * 2f64.powi(-28);
        if f64::from(least) < enough {
            sum = 0.0;
            for (k, (part, low)) in reaches.iter().enumerate() {
                let next = sum + part;
                let added = next - sum;
                let lost = (sum - (next - added)) + (part - added);
                if f64::from(*low) >= enough && lost == 0.0 {
                    sum = next;
                    continue;
                }
                for v in (k * PIECE..n.min((k + 1) * PIECE)).filter(|&v| !s.is_ripped(v)) {
                    for &w in s.rings.within(v, in_use(s)) {
                        sum += f64::from(length(less(&s.at[w as usize], &s.at[v])));
                    }
                }
            }
        }
        // T:er-count
        // cubes as wide as the neighbours in use are far, on average
        let make = if field.bounded {
            Buckets::bounded
        } else {
            Buckets::new
        };
        let near = make(
            &s.at,
            (sum / neighbours as f64) as f32,
            |v| !s.is_ripped(v),
            s.threads,
        );
        let mut out = vec![false; n.div_ceil(PIECE)];
        // T:er-buckets
        let jobs = pieces(&mut parts, PIECE).into_iter().zip(&mut out);
        each(s.threads, jobs.collect(), |((first, parts), out)| {
            for (i, part) in parts.iter_mut().enumerate() {
                let v = first + i;
                if s.is_ripped(v) {
                    continue;
                }
                let p = &s.at[v];
                *out |= near.is_beyond(p);
                for w in near.around(p) {
                    if w as usize == v || is_known(s, v, w) {
                        continue;
                    }
                    let (_, r) = repelled(less(p, &s.at[w as usize]));
                    let r = r * r * r;
                    part[0] += 1.0 / f64::from(r * r);
                }
            }
        });
        *beyond |= out.contains(&true);
        // T:er-repel
    }
    let mut sums = [0f64; 3];
    for part in &parts {
        for k in 0..3 {
            sums[k] += part[k];
        }
    }
    let [r, spring, missed] = sums;
    let mut drawn = 0f64;
    if terms.spring != 0.0 {
        for v in (0..n).filter(|&v| !s.is_ripped(v)) {
            let square = |&w: &u32| {
                let l = length(less(&s.at[w as usize], &s.at[v]));
                f64::from(l * l)
            };
            drawn += scale * s.rings.within(v, 1).iter().map(square).sum::<f64>();
        }
    }
    let mut sum = f64::from(terms.repulsion) * r;
    if terms.spring != 0.0 {
        sum += f64::from(terms.spring) * drawn;
    }
    sum = (sum + f64::from(terms.tangential_spring) * spring) + f64::from(terms.intensity) * missed;
    // (how far from the targets' places counts in place of the intensities missed, when it has a weight)
    if terms.location != 0.0 {
        let (mut far, mut count) = (0f64, 0usize);
        for (v, t) in targets.iter().enumerate().filter(|(v, _)| !s.is_ripped(*v)) {
            let d: [f64; 3] = std::array::from_fn(|k| f64::from(s.at[v][k] - t.at[k]));
            far += (d[0] * d[0] + d[1] * d[1]) + d[2] * d[2];
            count += 1;
        }
        sum += f64::from(terms.location) * far;
        return Errors {
            rms: sse::sqrt64(sse::div64(far, count as f64)),
            sum,
        };
    }
    Errors {
        rms: sse::sqrt64(sse::div64(missed, aimed as f64)),
        sum,
    }
}

/// An offset's length, its squares added as FreeSurfer's spacing of vertices does.
#[inline(always)]
fn length(e: [f32; 3]) -> f32 {
    (e[2] * e[2] + (e[0] * e[0] + e[1] * e[1])).sqrt()
}

/// The square of an offset's part beside a normal.
#[inline(always)]
fn beside(e: [f32; 3], n: [f32; 3]) -> f32 {
    let c = dot(e, n);
    let e = [e[0] - c * n[0], e[1] - c * n[1], e[2] - c * n[2]];
    dot(e, e)
}

/// The springs' and the targets' part of the errors, of some vertices. Gives the distances to their two rings added up, and the smallest
/// above 0.
struct Missed<'a, T> {
    s: &'a Shape,
    packs: &'a Packs,
    places: &'a [Four],
    field: &'a Field<'a, T>,
    targets: &'a [Target],
    scale: f64,
    first: usize,
    parts: &'a mut [[f64; 3]],
    values: &'a mut [f64],
}

impl<T: Voxel> Kernel for Missed<'_, T> {
    type Out = (f64, f32);
    #[inline(always)]
    fn run<const BYTES: usize>(self) -> (f64, f32) {
        let (volume, way) = (self.field.volume, self.field.way);
        let packs = &self.packs.packs[self.first / LANES..];
        let mut sum = [0f64; LANES];
        let mut least = Many([f32::INFINITY; LANES]);
        let pieces = self
            .parts
            .chunks_mut(LANES)
            .zip(self.values.chunks_mut(LANES))
            .zip(packs)
            .enumerate();
        for (b, ((parts, values), pack)) in pieces {
            let first = self.first + b * LANES;
            let [x, y, z, free] = fetch_own(self.places, first);
            for half in 0..2 {
                let q = [
                    eight(|l| x.0[half * 8 + l].into()),
                    eight(|l| y.0[half * 8 + l].into()),
                    eight(|l| z.0[half * 8 + l].into()),
                ];
                let here = volume.at_eight(&way.of_eight(&q));
                for l in 0..8.min(values.len().saturating_sub(half * 8)) {
                    let i = half * 8 + l;
                    values[i] = here[l];
                    let t = self.targets[first + i].value;
                    if free.0[i] > 0.0 && t >= 0.0 {
                        let d = f64::from(t) - here[l];
                        parts[i][2] = d * d;
                    }
                }
            }
            if pack.rows == 0 {
                continue;
            }
            let p = [x, y, z];
            let [x, y, z, _] = fetch_own(&self.s.normal, first);
            let n = [x, y, z];
            let mut spring = [0f64; LANES];
            for (r, places) in self.packs.places(pack, pack.rows).iter().enumerate() {
                let [x, y, z, _] = fetch(self.places, places);
                let e = lanes::less([x, y, z], p);
                if r < usize::from(pack.near_rows) {
                    let c = dots(&e, &n);
                    let e = [
                        e[0].sub(c.mul(n[0])),
                        e[1].sub(c.mul(n[1])),
                        e[2].sub(c.mul(n[2])),
                    ];
                    let square = dots(&e, &e);
                    // (behind a vertex's first ring stands its second)
                    let own = many(|l| {
                        if (r as f32) < pack.near[l] {
                            square.0[l]
                        } else {
                            0.0
                        }
                    });
                    for l in 0..LANES {
                        spring[l] += f64::from(own.0[l]);
                    }
                }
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
            for (l, part) in parts.iter_mut().enumerate() {
                part[1] = self.scale * spring[l];
            }
        }
        let least = least.0.iter().fold(f32::INFINITY, |a, b| a.min(*b));
        (sum.iter().sum(), least)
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
    s.mesh.corners();
    filled(s.threads, at.len(), |v| {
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
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use larmorx_fs_surf::Mesh;

    use super::*;

    /// The averages in another order, on one thread and on several, beside FreeSurfer's way: vertex by vertex, neighbour by neighbour.
    #[test]
    fn averages_beside_the_plain_ones() {
        let mut state = 3u32;
        let mut draw = || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 8) as f32 / (1 << 24) as f32
        };
        // a ring of rings
        let (m, n) = (60u32, 60 * 60);
        let at = |a: u32, b: u32| (a % m) * m + b % m;
        let faces = (0..m).flat_map(|a| (0..m).map(move |b| (a, b)));
        let faces: Vec<[u32; 3]> = faces
            .flat_map(|(a, b)| {
                let c = [at(a, b), at(a + 1, b), at(a + 1, b + 1), at(a, b + 1)];
                [[c[0], c[1], c[2]], [c[0], c[2], c[3]]]
            })
            .collect();
        let places = (0..n).map(|v| [(v / m) as f32, (v % m) as f32, draw(), 0.0]);
        let mut s = Shape::new(Arc::new(Mesh::new(n as usize, faces)), places.collect(), 1);
        for v in 0..n as usize {
            if draw() < 0.1 {
                s.rip(v);
            }
        }
        let given: Vec<Four> = (0..n as usize)
            .map(|v| {
                let d = [0; 3].map(|_| if s.is_ripped(v) { 0.0 } else { draw() - 0.4 });
                [d[0], d[1], d[2], 0.0]
            })
            .collect();
        let mut want = given.clone();
        for _ in 0..5 {
            let was = want.clone();
            for v in (0..n as usize).filter(|&v| !s.is_ripped(v)) {
                let own = three(&was[v]);
                let mut sum = own.map(f64::from);
                let mut count = 1.0;
                for &w in s.rings.within(v, 1) {
                    let e = three(&was[w as usize]);
                    if !s.is_ripped(w as usize) && dot(own, e) >= 0.0 {
                        for k in 0..3 {
                            sum[k] += f64::from(e[k]);
                        }
                        count += 1.0;
                    }
                }
                want[v] = [sum[0] / count, sum[1] / count, sum[2] / count, 0.0].map(|c| c as f32);
            }
        }
        // (some order: every seventh)
        let order = (0..7).flat_map(|k| (k..n).step_by(7)).collect();
        let rings = Rings::new(&s, Order::new(order));
        for threads in [1, 3] {
            let mut got = given.clone();
            rings.average(&mut got, 5, threads);
            assert!(
                (0..n as usize).all(|v| got[v][..3] == want[v][..3]),
                "{threads}"
            );
        }
    }
}
