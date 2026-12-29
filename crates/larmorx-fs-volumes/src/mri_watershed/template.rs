// SPDX-License-Identifier: Apache-2.0
//! Whether the surface has a brain's shape (`specs/mri_watershed.md` §5.6): its folding and its distance from the middle
//! beside a template's. With `-atlas` the template is turned onto the surface first, and pulls it in the last fit.

use larmorx_core::defects::FS_1664;
use larmorx_core::math::{atan2f_glibc, cosf_glibc, sinf_glibc};
use larmorx_fs_core::atan::fast_atan2f;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::Shape;
use larmorx_fs_surf::fundamental::normalize;
use larmorx_fs_surf::map::Map;
use rayon::prelude::*;

use super::balloon::{Balloon, Grid, V3, three};
use super::options::Options;
use crate::of_freesurfer;
use crate::segmentation::parallel;
use crate::text::doubles;

/// Where a deviation is as good as none, and what stands for one.
const NONE: f64 = 1.192_092_895_507_812_5e-7;
const NO_DEVIATION: f64 = 4.0;
/// A value further than this above the template's is left out.
const ODD: f32 = 5.3;
/// A vertex is wrong from here on.
const WRONG: f64 = 25.0;
/// The template sphere's radius, mm.
const RADIUS: f32 = 100.0;
/// How many times a field is averaged with the neighbours'.
const SMOOTH: usize = 20;

/// The template at the surface's vertices, its fields scaled to the surface's own: the curvature, the distance.
pub struct Template {
    pub mean: [Vec<f32>; 2],
    pub variance: [Vec<f32>; 2],
}

/// Which field.
pub const CURVATURE: usize = 0;
pub const DISTANCE: usize = 1;

/// The vertices' middle.
pub fn middle(s: &Shape) -> [f64; 3] {
    let mut sum = [0f64; 3];
    for at in &s.at {
        (0..3).for_each(|a| sum[a] += f64::from(at[a]));
    }
    sum.map(|v| v / s.at.len() as f64)
}

/// Each vertex halfway to its neighbours' mean, all at once, so many times; the normals are those before the last of them.
pub fn smoothed(p: &mut Process, b: &mut Balloon, times: usize) {
    for _ in 0..times {
        b.normals(p);
        let at = (0..b.vertices())
            .map(|v| {
                let near = b.shape.rings.within(v, 1);
                let mut sum = [0f32; 3];
                for &j in near {
                    let y = b.shape.at[j as usize];
                    (0..3).for_each(|a| sum[a] += y[a]);
                }
                let k = near.len() as f32;
                let x = b.shape.at[v];
                let [a, b, c] = [0, 1, 2].map(|a| (x[a] + sum[a] / k) / 2.0);
                [a, b, c, x[3]]
            })
            .collect();
        b.shape.at = at;
    }
}

/// How the surface bends at each vertex, averaged.
pub fn bends(p: &mut Process, b: &Balloon) -> Result<Vec<f32>, Stop> {
    let mut copy = b.shape.clone();
    copy.set_hops(p, 2)?;
    copy.measure(p)?;
    let mut bends = copy.curvatures(p)?.map(|c| c.mean).unwrap_or_default();
    b.averaged(&mut bends, SMOOTH);
    Ok(bends)
}

/// How far each vertex lies from their middle.
pub fn distances(b: &Balloon) -> Vec<f64> {
    let to = middle(&b.shape);
    let far = |at: &[f32; 4]| {
        let d = [0, 1, 2].map(|a| f64::from(at[a]) - to[a]);
        (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
    };
    b.shape.at.iter().map(far).collect()
}

/// The same, averaged.
pub fn even_distances(b: &Balloon) -> Vec<f32> {
    let mut far: Vec<f32> = distances(b).into_iter().map(|d| d as f32).collect();
    b.averaged(&mut far, SMOOTH);
    far
}

/// The template's four images beside each other: a pixel's curvature, its variance, the distance, its variance.
struct Picture {
    size: [usize; 2],
    pixels: Vec<[f32; 4]>,
}

impl Picture {
    fn of(m: &Map) -> Picture {
        let pixel = |k: usize| [0, 1, 3, 4].map(|f| m.frames[f][k]);
        Picture {
            size: [m.cols, m.rows],
            pixels: (0..m.cols * m.rows).map(pixel).collect(),
        }
    }

    /// The template in a direction as the errors see it (`specs/mris_register.md` §4, sampling B).
    #[inline(always)]
    fn at(&self, q: V3) -> [f32; 4] {
        let [x, y, z] = onto_the_sphere(q);
        let d = (RADIUS * RADIUS - z * z).max(0.0);
        let phi = atan2f_glibc(d.sqrt(), z);
        let (of, [a, b, c, d]) = self.corners(fast_atan2f(y, x).0, phi, true);
        std::array::from_fn(|k| ((d * of[3][k] + c * of[2][k]) + a * of[0][k]) + b * of[1][k])
    }

    /// The same as a vertex reads it (`specs/mrisp_paint.md` §3): on a sphere of that radius, by the C library's arctangent.
    fn read(&self, [x, y, z]: V3, radius: f32) -> [f32; 4] {
        let d = (radius * radius - z * z).max(0.0);
        let phi = atan2f_glibc(d.sqrt(), z);
        let theta = atan2f_glibc(y / radius, x / radius);
        let (of, [a, b, c, d]) = self.corners(theta, phi, false);
        std::array::from_fn(|k| ((c * of[2][k] + d * of[3][k]) + a * of[0][k]) + b * of[1][k])
    }

    /// The four pixels around a direction and their weights. `turned`: a pixel behind the pole lies half a turn further.
    #[inline(always)]
    fn corners(&self, mut theta: f32, phi: f32, turned: bool) -> ([&[f32; 4]; 4], [f32; 4]) {
        if theta < 0.0 {
            theta = (std::f64::consts::TAU + f64::from(theta)) as f32;
        }
        let [cols, rows] = self.size;
        let u = (f64::from(cols as f32 * phi) / std::f64::consts::PI) as f32;
        let v = (f64::from(rows as f32 * theta) / std::f64::consts::TAU) as f32;
        let (u0, v0) = (u.floor(), v.floor());
        let (du, dv) = (u - u0, v - v0);
        let pixel = |u: f32, v: f32| {
            let (mut u, mut v) = (u as i64, v as i64);
            let (c, r) = (cols as i64, rows as i64);
            if u >= c {
                u = 2 * c - u - 1;
                v += if turned { r / 2 } else { 0 };
            }
            if v >= r {
                v -= r;
            }
            &self.pixels[(v.clamp(0, r - 1) * c + u.clamp(0, c - 1)) as usize]
        };
        let (eu, ev) = (1.0 - du, 1.0 - dv);
        let (u1, v1) = (u.ceil(), v.ceil());
        (
            [pixel(u0, v0), pixel(u1, v0), pixel(u0, v1), pixel(u1, v1)],
            [eu * ev, du * ev, eu * dv, du * dv],
        )
    }
}

/// A place moved along its ray onto the template's sphere.
#[inline(always)]
fn onto_the_sphere(q: V3) -> V3 {
    let r = f64::from(RADIUS);
    let [x, y, z] = q.map(|c| c * c);
    let far = ((x + y) + z).sqrt();
    if (far - RADIUS).abs() < f32::EPSILON {
        return q;
    }
    let square = r * r;
    let sum = |by: f64| (f64::from(x) / by + f64::from(y) / by) + f64::from(z) / by;
    let f = sum(square * square * square);
    let g = 2.0 * sum(square * square);
    let h = sum(square) - 1.0;
    let root = (g * g - 4.0 * f * h).sqrt() as f32;
    let d = (-g + f64::from(root)) / (2.0 * f);
    q.map(|c| (f64::from(c) + d * f64::from(c) / square) as f32)
}

/// How far the two fields lie from the template's when the vertices are at `at`: the mean of the squares and their variance.
fn error(picture: &Picture, own: &[Vec<f32>; 2], at: impl Iterator<Item = V3>) -> [f64; 2] {
    let mut sums = [(0u32, 0f64, 0f64); 2];
    for (v, q) in at.enumerate() {
        let t = picture.at(q);
        for (k, sums) in sums.iter_mut().enumerate() {
            let deviation = match f64::from(t[2 * k + 1]).sqrt() {
                d if d < NONE => NO_DEVIATION,
                d => d,
            };
            let z = (f64::from(own[k][v]) - f64::from(t[2 * k])) / deviation;
            let short = z as f32;
            if !short.is_finite() || short > ODD {
                continue;
            }
            let z = z * z;
            sums.0 += 1;
            sums.1 += z;
            sums.2 += z * z;
        }
    }
    let of = sums.map(|(n, sum, squares)| {
        if n == 0 {
            return [1000.0; 2];
        }
        let mean = sum / f64::from(n);
        [mean, squares / f64::from(n) - mean * mean]
    });
    [0, 1].map(|k| (of[0][k] + of[1][k]) / 2.0)
}

/// A turn about the three axes.
struct Turn([V3; 3]);

impl Turn {
    fn of([a, b, g]: V3) -> Turn {
        let [(sa, ca), (sb, cb), (sg, cg)] = [a, b, g].map(|v| (sinf_glibc(v), cosf_glibc(v)));
        // (each row: what x, z and y are taken times)
        Turn([
            [ca * cb, -ca * cg * sb - sa * sg, cg * sa - ca * sb * sg],
            [-cb * sa, cg * sa * sb - ca * sg, ca * cg + sa * sb * sg],
            [sb, cb * cg, cb * sg],
        ])
    }

    #[inline(always)]
    fn on(&self, [x, y, z]: V3) -> V3 {
        let [a, b, c] = &self.0;
        [
            (x * a[0] + z * a[1]) + y * a[2],
            (x * b[0] + z * b[1]) + y * b[2],
            (z * c[1] + x * c[0]) + y * c[2],
        ]
    }
}

/// The least error of all turns within some ranges, each range from the turn that the one before it left.
fn aligned(
    p: &mut Process,
    picture: &Picture,
    own: &[Vec<f32>; 2],
    at: &mut [V3],
    first: [f64; 2],
    threads: usize,
) -> [f64; 2] {
    let mut best = first;
    for degrees in [32.0f32, 16.0, 8.0, 4.0] {
        let range = (f64::from(degrees) * std::f64::consts::PI / 180.0) as f32;
        let angle = |k: usize| (k as f32 - 4.0) * (range / 4.0);
        let turns: Vec<V3> = (0..729)
            .map(|k| [k / 81, k / 9 % 9, k % 9].map(angle))
            .collect();
        let errors: Vec<[f64; 2]> = parallel(threads, || {
            let of = |turn: &V3| {
                let turn = Turn::of(*turn);
                error(picture, own, at.iter().map(|&q| turn.on(q)))
            };
            turns.par_iter().map(of).collect()
        });
        let mut least: Option<usize> = None;
        for (k, e) in errors.iter().enumerate() {
            if e[0] < best[0] {
                (best, least) = (*e, Some(k));
            }
        }
        let turn = least.map_or([0.0; 3], |k| turns[k]);
        if least.is_some() {
            let turn = Turn::of(turn);
            at.iter_mut().for_each(|q| *q = turn.on(*q));
        }
        let [a, b, g] = turn.map(|v| f64::from(v) * 180.0 / std::f64::consts::PI);
        p.put_out(&doubles(
            "\n      scanning %5.2f degree nbhd, min sse = %5.2f at (%5.2f, %5.2f, %5.2f)",
            &[f64::from(degrees), best[0], a, b, g],
        ));
    }
    best
}

/// §5.6: the surface smoothed, compared with the template; the template's fields as the last fit has them.
pub fn check(
    p: &mut Process,
    o: &Options,
    b: &mut Balloon,
    grid: &Grid,
    threads: usize,
) -> Result<Template, Stop> {
    p.put_out(b"\n\n*********************VALIDATION*********************\n");
    let mut sphere = Balloon::read(p, "ic5.tri", grid.clone(), threads)?;
    let to = middle(&sphere.shape);
    let n = sphere.vertices() as f64;
    let mut far = 0f64;
    for at in &mut sphere.shape.at {
        for a in 0..3 {
            at[a] = (f64::from(at[a]) - to[a]) as f32;
            far += f64::from(at[a]) * f64::from(at[a]);
        }
    }
    // (their root mean square a float)
    let scale = f64::from(RADIUS) / f64::from((far / n).sqrt() as f32);
    for at in &mut sphere.shape.at {
        (0..3).for_each(|a| at[a] = (f64::from(at[a]) * scale) as f32);
    }
    smoothed(p, b, 10);
    let plain = [bends(p, b)?, even_distances(b)];
    let mut own = plain.clone();
    for field in &mut own {
        normalize(p, &b.shape, field);
    }
    let name = "average/rigidly_aligned_brain_template.tif";
    let file = of_freesurfer::file(p, name).unwrap_or_else(|| [b"/", name.as_bytes()].concat());
    let map = Map::read(p, &file)?.filter(|m| m.frames.len() >= 5);
    let Some(map) = map else {
        return Err(Stop::Exit(1));
    };
    let picture = Picture::of(&map);
    let mut at: Vec<V3> = sphere.shape.at.iter().map(three).collect();
    let before = error(&picture, &own, at.iter().copied());
    let mut after = before;
    if o.shape {
        p.put_out(b"\nRigid alignment...");
        after = aligned(p, &picture, &own, &mut at, before, threads);
        for (to, q) in sphere.shape.at.iter_mut().zip(&at) {
            to[..3].copy_from_slice(q);
        }
        p.put_out(b"\ndone");
    } else {
        p.put_out(b"\nNo Rigid alignment: -atlas Mode Off (basic atlas / no registration)");
    }
    for (when, [sse, variance]) in [("before", before), ("after ", after)] {
        let text = format!("\n      {when} rotation: sse = %2.2f, sigma = %2.2f");
        p.put_out(&doubles(&text, &[sse, variance.sqrt()]));
    }
    let radius = sphere.shape.mean_radius() as f32;
    let read: Vec<[f32; 4]> = at.iter().map(|&q| picture.read(q, radius)).collect();
    let field = |f: usize| read.iter().map(|r| r[f]).collect();
    let mut template = Template {
        mean: [field(0), field(2)],
        variance: [field(1), field(3)],
    };
    inaccurate(p, &own, &template);
    p.put_out(b"\nScaling of atlas fields onto current surface fields");
    if o.shape {
        template.scale(CURVATURE, &plain[CURVATURE]);
        template.scale(DISTANCE, &plain[DISTANCE]);
    }
    Ok(template)
}

/// §5.6.5: how many vertices lie far from the template.
fn inaccurate(p: &mut Process, own: &[Vec<f32>; 2], t: &Template) {
    p.put_out(b"\nLocalization of inacurate regions: Erosion-Dilation steps");
    let n = own[0].len();
    let (mut wrong, mut sum, mut squares) = (0u32, 0f64, 0f64);
    let parts = [0, 1].map(|k| {
        let of = own[k].iter().zip(&t.mean[k]).zip(&t.variance[k]);
        of.map(|((v, m), s)| f64::from((v - m) * (v - m) / s))
    });
    let [bends, far] = parts;
    for (bend, far) in bends.zip(far) {
        let s = (bend + far) / 2.0;
        sum += s;
        squares += s * s;
        wrong += u32::from(s >= WRONG);
    }
    let of = sum / n as f64;
    let deviation = (squares / n as f64 - of * of).sqrt();
    p.note(&FS_1664, "every wrong vertex cleared");
    p.put_out(&doubles(
        "\n      the sse mean is %5.2f, its var is %5.2f   ",
        &[of, deviation],
    ));
    p.put_out(&doubles(
        "\n      before Erosion-Dilatation %5.2f%% of inacurate vertices",
        &[100.0 * f64::from(wrong) / n as f64],
    ));
    p.put_out(b"\n      after  Erosion-Dilatation  0.00% of inacurate vertices");
    p.put_out(b"\n      Validation of the shape of the surface done.");
}

impl Template {
    /// §5.6.6: one of the fields scaled to the surface's own, then again by the vertices that lie near it.
    pub fn scale(&mut self, field: usize, own: &[f32]) {
        /// How far a vertex may lie off (in variances), when the scaling ends, how often it is done at most.
        const NEAR: f64 = 10.0;
        const END: f64 = 0.01;
        const TIMES: usize = 10;
        let (means, variances) = (&mut self.mean[field], &mut self.variance[field]);
        let mut last = spread(own);
        let from = spread(means);
        rescaled(means, variances, from, last);
        let mut change = 0.1;
        for _ in 0..TIMES {
            // (the squares' sum goes on from the last variance, as FreeSurfer's does)
            let (mut n, mut squares) = (0u32, last[1]);
            let mut sum = f64::from(u8::from(last[1] == 0.0));
            for ((&v, &m), &variance) in own.iter().zip(&*means).zip(&*variances) {
                let d = f64::from(v - m);
                if d * d / f64::from(variance) < NEAR {
                    let v = f64::from(v);
                    n += 1;
                    sum += v;
                    squares += v * v;
                }
            }
            let mean = sum / f64::from(n);
            let now = [mean, squares / f64::from(n) - mean * mean];
            rescaled(means, variances, last, now);
            change = (change + (now[0] - last[0]).abs() / now[1].sqrt()) / 2.0;
            last = now;
            if change <= END {
                break;
            }
        }
    }
}

/// A field's mean and variance.
fn spread(v: &[f32]) -> [f64; 2] {
    let (sum, squares) = v.iter().fold((0f64, 0f64), |(s, q), &v| {
        let v = f64::from(v);
        (s + v, q + v * v)
    });
    let mean = sum / v.len() as f64;
    [mean, squares / v.len() as f64 - mean * mean]
}

/// Means and variances taken from one field's mean and variance to another's.
fn rescaled(means: &mut [f32], variances: &mut [f32], [from, was]: [f64; 2], [to, is]: [f64; 2]) {
    for (m, v) in means.iter_mut().zip(variances) {
        *m = (((f64::from(*m) - from) * is.sqrt()) / was.sqrt() + to) as f32;
        *v = (f64::from(*v) * (is / was)) as f32;
    }
}
