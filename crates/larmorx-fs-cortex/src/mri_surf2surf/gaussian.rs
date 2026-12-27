// SPDX-License-Identifier: Apache-2.0
//! `--conv`: values convolved with a Gaussian on a sphere (spec §5).
//!
//! A vertex gets every value within 3.5 standard deviations, each by the Gaussian's height at its distance along the sphere, not divided
//! by the heights' sum. Which vertices those are, and the order they are added in (the sums are `float`s), is found from vertex to
//! neighbour: FreeSurfer goes to a vertex' first neighbour within reach, from there to that one's, and comes back for the next; so a
//! surface that is no sphere has only what hangs together. The way is walked once for all frames.

use larmorx_core::math::{acos, cos, exp, log};
use larmorx_fs_core::sse::{add32, mul64, narrow, widen};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::threads::each;
use larmorx_fs_surf::{Columns, Mesh, Shape, Surface};

use crate::speech::{number, say};

/// The reach in standard deviations.
const REACH: f64 = 3.5;
/// What FreeSurfer adds to the reach' cosine.
const SLACK: f64 = 1.0001;
/// The vertices of a job.
const PIECE: usize = 256;

/// The vertex whose neighbours FreeSurfer's program prints.
const SHOWN: usize = 10_000;

/// The standard deviation of a Gaussian of a width.
pub(super) fn deviation(fwhm: f64) -> f64 {
    fwhm / log(256.0).sqrt()
}

/// The Gaussian at the vertices.
struct Hill<'a> {
    at: &'a Columns,
    mesh: &'a Mesh,
    radius: f64,
    /// Twice the variance, the height, and the least product of two places within reach.
    spread: f64,
    height: f64,
    least: f64,
}

/// What a thread needs to walk: the vertices seen (by the walk's number), the way back, what it found.
struct Walk {
    seen: Vec<u32>,
    now: u32,
    back: Vec<(u32, u32)>,
    found: Vec<(u32, f64)>,
}

impl Walk {
    fn new(n: usize) -> Walk {
        Walk {
            seen: vec![0; n],
            now: 0,
            back: Vec::new(),
            found: Vec::new(),
        }
    }
}

impl Hill<'_> {
    /// The product of two vertices' places, in `float`.
    #[inline(always)]
    fn product(&self, a: [f32; 3], v: u32) -> f64 {
        let b = self.at.at(v as usize);
        f64::from(a[0] * b[0] + a[1] * b[1] + a[2] * b[2])
    }

    fn weight(&self, product: f64) -> f64 {
        let cosine = product / (self.radius * self.radius);
        let far = self.radius * acos(cosine.clamp(-1.0, 1.0));
        self.height * exp(-(far * far) / self.spread)
    }

    /// The vertices within reach of `centre`, in FreeSurfer's order, with their weights.
    fn walk(&self, w: &mut Walk, centre: u32) {
        w.found.clear();
        w.now += 1;
        let a = self.at.at(centre as usize);
        let product = self.product(a, centre);
        if product < self.least {
            return;
        }
        let near = self.mesh.neighbours();
        w.seen[centre as usize] = w.now;
        w.found.push((centre, self.weight(product)));
        w.back.push((centre, 0));
        while let Some((v, k)) = w.back.last_mut() {
            let Some(&next) = near.of(*v as usize).get(*k as usize) else {
                w.back.pop();
                continue;
            };
            *k += 1;
            if w.seen[next as usize] == w.now {
                continue;
            }
            let product = self.product(a, next);
            if product < self.least {
                continue;
            }
            w.seen[next as usize] = w.now;
            w.found.push((next, self.weight(product)));
            w.back.push((next, 0));
        }
    }
}

/// The mean and the deviation of some numbers, as FreeSurfer computes them.
fn spread(v: impl Iterator<Item = f64>) -> [f64; 2] {
    let (mut sum, mut squares, mut n) = (0.0, 0.0, 0.0);
    for x in v {
        sum += x;
        squares += x * x;
        n += 1.0;
    }
    let mean = sum / n;
    [mean, (n * (squares / n - mean * mean) / (n - 1.0)).sqrt()]
}

/// The values (a `float` a vertex, frame after frame) convolved with a Gaussian of a width.
pub(super) fn convolve(
    p: &mut Process,
    s: &Surface,
    values: &mut [u8],
    fwhm: f64,
    threads: usize,
) -> Result<(), Stop> {
    let at = &s.position;
    let n = at.len();
    if n == 0 {
        return Ok(());
    }
    let long = |[x, y, z]: [f32; 3]| x * x + y * y + z * z;
    let radius = f64::from(long(at.at(0))).sqrt();
    let std = deviation(fwhm);
    let hill = Hill {
        at,
        mesh: &s.mesh,
        radius,
        spread: 2.0 * (std * std),
        height: 1.0 / (std::f64::consts::PI * (2.0 * (std * std))),
        least: radius * radius * cos(REACH * std / radius) * SLACK,
    };
    let numbers = [
        radius,
        std,
        REACH * std,
        hill.spread,
        hill.height,
        hill.least,
    ];
    let titles = ["Radius", "gstd", "dmax", "GVar2", "f", "dpt"];
    let words = titles.iter().zip(numbers);
    let words: Vec<Vec<u8>> = words
        .map(|(t, v)| [t.as_bytes(), b" = ", &number(v)].concat())
        .collect();
    say(p, &[&words.join(&b", "[..])]);
    let shape = Shape::measured(p, s, threads)?;
    let area = f64::from(shape.totals.area);
    say(p, &[b"Total Area = ", &number(area), b" "]);
    let pair =
        |[mean, deviation]: [f64; 2]| [&number(mean)[..], b" +/- ", &number(deviation)].concat();
    // (every vertex' distances to its neighbours)
    let far = shape.distance.values().unwrap_or_default();
    let near = |v: usize| far.get(shape.rings.places(v, 1)).unwrap_or_default();
    let far = spread((0..n).flat_map(near).map(|&d| f64::from(d)));
    say(p, &[b"Dist   = ", &pair(far)]);
    let radii = spread(at.triples().map(|a| f64::from(long(a).sqrt())));
    say(p, &[b"Radius = ", &pair(radii)]);
    say(p, &[format!("nvertices = {n}").as_bytes()]);

    if n > SHOWN {
        // (FreeSurfer's program shows one vertex' neighbours whoever asks; harmless, so kept)
        let mut w = Walk::new(n);
        hill.walk(&mut w, SHOWN as u32);
        for &(u, weight) in &w.found {
            let product = hill.product(at.at(SHOWN), u);
            let cosine = (product / (radius * radius)).clamp(-1.0, 1.0);
            let angle = acos(cosine);
            let numbers = [product, cosine, angle, radius * angle, weight].map(number);
            let first = format!("{SHOWN} {u} ");
            say(p, &[first.as_bytes(), &numbers.join(&b' ')]);
        }
    }
    let frames = values.len() / (4 * n);
    let from: Vec<f32> = values
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect();
    let odd = from.iter().any(|v| !v.is_finite());
    // (each job: some vertices, all frames)
    let mut out = vec![0f32; from.len()];
    let jobs: Vec<(usize, &mut [f32])> =
        out.chunks_mut(PIECE * frames.max(1)).enumerate().collect();
    each(threads, jobs, |(k, to)| {
        let mut w = Walk::new(n);
        for (v, to) in to.chunks_mut(frames).enumerate() {
            hill.walk(&mut w, (k * PIECE + v) as u32);
            for &(u, weight) in &w.found {
                for (f, to) in to.iter_mut().enumerate() {
                    let x = from[f * n + u as usize];
                    // (of several numbers that are none the last one stays, as in FreeSurfer's program)
                    *to = if odd {
                        add32(narrow(mul64(widen(x), weight)), *to)
                    } else {
                        *to + (weight * f64::from(x)) as f32
                    };
                }
            }
        }
    });
    let to = values.as_chunks_mut::<4>().0;
    for (f, frame) in to.chunks_mut(n).enumerate() {
        for (v, x) in frame.iter_mut().enumerate() {
            *x = out[v * frames + f].to_le_bytes();
        }
    }
    Ok(())
}
