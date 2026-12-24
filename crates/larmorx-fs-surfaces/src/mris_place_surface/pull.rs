// SPDX-License-Identifier: Apache-2.0
//! What moves a vertex (`specs/freesurfer-mris-place-surface.md` §8.5) and how far the surface is from where it shall be (§8.7).

use larmorx_core::vnl_qr::Qr;
use larmorx_fs_core::Process;
use larmorx_fs_surf::shape::{Four, Shape};
use larmorx_fs_surf::terms::Planes;
use larmorx_fs_surf::threads::{each, pieces};

use super::buckets::Buckets;
use super::grid::{Grid, Voxel, Way, gauss};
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
    at: Vec<(f64, f64)>,
}

/// Every free vertex's pull; 0 for the still ones.
pub(crate) fn pull<T: Voxel>(
    p: &mut Process,
    s: &Shape,
    field: &Field<T>,
    terms: &Terms,
    targets: &[Target],
    sigma: f64,
    other: Option<&Other>,
    refused: &[bool],
    averages: i32,
) -> Vec<Four> {
    let n = s.vertices();
    // the smoothings the targets were found with: a handful
    let mut feels: Vec<Feel> = Vec::new();
    for (v, t) in targets.iter().enumerate() {
        if !s.is_ripped(v) && !feels.iter().any(|f| f.sigma == t.sigma) {
            let q = if t.sigma == 0.0 {
                sigma
            } else {
                t.sigma.into()
            };
            let k = (q / 2.0).min(field.voxel / 2.0);
            let mut at = Vec::new();
            let mut d = k;
            while d <= 2.0 * q {
                at.push((d, gauss(p, -d * d / (2.0 * q * q))));
                d += k;
            }
            feels.push(Feel { sigma: t.sigma, at });
        }
    }
    let away = other
        .filter(|_| terms.other_repulsion > 0.0)
        .map(|o| (o, Buckets::new(&o.at, 1.0, |v| !s.is_ripped(v))));
    let mut to = vec![[0f32; 4]; n];
    each(s.threads, pieces(&mut to, PIECE), |(first, to)| {
        for (i, d) in to.iter_mut().enumerate() {
            let v = first + i;
            if s.is_ripped(v) {
                continue;
            }
            let (at, normal) = (&s.at[v], three(&s.normal[v]));
            let t = &targets[v];
            if t.value >= 0.0
                && let Some(feel) = feels.iter().find(|f| f.sigma == t.sigma)
            {
                let c = f64::from(terms.intensity) * towards(field, at, normal, t.value, feel);
                for k in 0..3 {
                    d[k] += (f64::from(normal[k]) * c) as f32;
                }
            }
            if let Some((o, near)) = &away
                && !refused[v]
            {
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
        }
    });
    // T:pull-image
    average(s, &mut to, averages);
    // T:pull-average
    let near = (terms.repulsion > 0.0).then(|| Buckets::new(&s.at, 1.0, |v| !s.is_ripped(v)));
    let planes = s.tangent_planes();
    // T:pull-planes
    each(s.threads, pieces(&mut to, PIECE), |(first, to)| {
        for (i, d) in to.iter_mut().enumerate() {
            let v = first + i;
            if s.is_ripped(v) {
                continue;
            }
            let normal = three(&s.normal[v]);
            if let Some(near) = &near {
                repel(s, v, near, terms.repulsion, d);
            }
            // the mean offset of the first ring, along the normal and beside it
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
                d[k] +=
                    (f64::from(terms.normal_spring) * f64::from(c) * f64::from(normal[k])) as f32;
            }
            let e = bend(s, v, &planes);
            for k in 0..3 {
                d[k] += terms.curvature * e * normal[k];
            }
            for k in 0..3 {
                let side = m[k] - c * normal[k];
                d[k] += (f64::from(terms.tangential_spring) * f64::from(side)) as f32;
            }
        }
    });
    to
}

/// How far, and which way along the normal, the target's intensity lies.
#[inline(always)]
fn towards<T: Voxel>(
    field: &Field<T>,
    at: &Four,
    normal: [f32; 3],
    target: f32,
    feel: &Feel,
) -> f64 {
    let here = field.volume.at(field.way.single(three(at)).map(f64::from));
    let (mut out, mut inside, mut all) = (0f64, 0f64, 0f64);
    for &(d, w) in &feel.at {
        let e = normal.map(|c| d * f64::from(c));
        let to = |sign: f64| {
            field.volume.at(field
                .way
                .of(std::array::from_fn(|k| f64::from(at[k]) + sign * e[k])))
        };
        out += w * to(1.0);
        inside += w * to(-1.0);
        all += w;
    }
    let change = (out / all - inside / all) / 2.0;
    let sign = if change.abs() < f64::from(f32::EPSILON) || change < 0.0 {
        -1.0
    } else {
        1.0
    };
    (f64::from(target) - here).clamp(-5.0, 5.0) * sign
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
    let known = s.rings.within(v, 2);
    let mut sum = [0f32; 3];
    let mut n = 0;
    for &w in near.around(p) {
        if w as usize == v || known.contains(&w) {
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

/// How far a vertex lies under the smooth sheet through its two rings: the constant of a fitted paraboloid.
#[inline(always)]
fn bend(s: &Shape, v: usize, planes: &Planes) -> f32 {
    let normal = three(&s.normal[v]);
    let [e1, e2] = planes[v];
    let ring = s.rings.within(v, 2);
    if ring.len() < 5 {
        return 0.0;
    }
    let mut rows = Vec::with_capacity(ring.len());
    let mut squares = [[0f32; 5]; 5];
    for &w in ring {
        let e = less(&s.at[w as usize], &s.at[v]);
        let (h, x, y) = (dot(e, normal), dot(e1, e), dot(e2, e));
        let row = [x * x, y * y, x, y, 1.0];
        for r in 0..5 {
            for c in 0..5 {
                squares[r][c] += row[r] * row[c];
            }
        }
        rows.push((row, h));
    }
    let qr = Qr::new(squares.as_flattened(), 5, 5);
    let (inverse, _) = qr.inverse();
    let last = &inverse[20..25];
    if inverse.iter().any(|c| !c.is_finite()) || qr.determinant() == 0.0 {
        return 0.0;
    }
    let mut e = 0f32;
    for (row, h) in rows {
        let mut c = 0f32;
        for k in 0..5 {
            c += last[k] * row[k];
        }
        e += c * h;
    }
    e
}

/// How far the surface is from its targets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Errors {
    /// The root of the mean square of the intensities missed.
    pub rms: f64,
    /// Every counted term, weighed.
    pub sum: f64,
}

pub(crate) fn errors<T: Voxel>(
    s: &Shape,
    field: &Field<T>,
    terms: &Terms,
    targets: &[Target],
    first_area: f32,
) -> Errors {
    let repulsion = if terms.repulsion > 0.0 {
        // cubes as wide as the neighbours in use are far, on average
        let (mut sum, mut n) = (0f64, 0usize);
        for v in 0..s.vertices() {
            if s.is_ripped(v) {
                continue;
            }
            for &w in s.rings.within(v, 2) {
                let e = less(&s.at[w as usize], &s.at[v]);
                sum += f64::from((e[2] * e[2] + (e[0] * e[0] + e[1] * e[1])).sqrt());
                n += 1;
            }
        }
        let width = (sum / n as f64) as f32;
        Some(Buckets::new(&s.at, width, |v| !s.is_ripped(v)))
    } else {
        None
    };
    let scale = f64::from(first_area / s.totals.area);
    // each vertex's part of the three sums
    let mut parts = vec![[0f64; 3]; s.vertices()];
    each(s.threads, pieces(&mut parts, PIECE), |(first, parts)| {
        for (i, part) in parts.iter_mut().enumerate() {
            let v = first + i;
            if s.is_ripped(v) {
                continue;
            }
            let p = &s.at[v];
            if let Some(near) = &repulsion {
                let known = s.rings.within(v, 2);
                let mut sum = 0f64;
                for &w in near.around(p) {
                    if w as usize == v || known.contains(&w) {
                        continue;
                    }
                    let (_, r) = repelled(less(p, &s.at[w as usize]));
                    let r = r * r * r;
                    sum += 1.0 / f64::from(r * r);
                }
                part[0] = sum;
            }
            let normal = three(&s.normal[v]);
            let mut sum = 0f64;
            for &w in s.rings.within(v, 1) {
                let e = less(&s.at[w as usize], p);
                let c = dot(e, normal);
                let e: [f32; 3] = std::array::from_fn(|k| e[k] - c * normal[k]);
                sum += f64::from(dot(e, e));
            }
            part[1] = scale * sum;
            if targets[v].value >= 0.0 {
                let here = field.volume.at(field.way.single(three(p)).map(f64::from));
                let d = f64::from(targets[v].value) - here;
                part[2] = d * d;
            }
        }
    });
    let mut sums = [0f64; 3];
    for part in &parts {
        for k in 0..3 {
            sums[k] += part[k];
        }
    }
    let n = (0..s.vertices())
        .filter(|&v| !s.is_ripped(v) && targets[v].value >= 0.0)
        .count();
    let [r, spring, missed] = sums;
    Errors {
        rms: (missed / n as f64).sqrt(),
        sum: (f64::from(terms.repulsion) * r + f64::from(terms.tangential_spring) * spring)
            + f64::from(terms.intensity) * missed,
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
