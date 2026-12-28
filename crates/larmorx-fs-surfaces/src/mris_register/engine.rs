// SPDX-License-Identifier: Apache-2.0
//! recon-all's registration, larmorx's own way (`specs/freesurfer-mris-register.md`): what is lowered and in which order is FreeSurfer's,
//! how it is computed is [`larmorx_fs_surf::globe`]'s: every sum over the vertices, the neighbours and the faces sixteen side by side, the
//! averages as a polynomial of a few, the energy and its pull in one pass.
//!
//! **The first rotation is looked for from several places.** The sum it lowers has more than one lowest point; FreeSurfer goes from a
//! coarse grid's best to the next finer one's around it, and on one of the twelve hemispheres of the specification ends in the worse of
//! two. Here every low point of the coarse grid is followed, on a part of the vertices, and the best of what they lead to is taken with
//! all of them.

use std::collections::HashMap;
use std::time::Instant;

use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::Surface;
use larmorx_fs_surf::globe::flat::{Laid, Size, blur};
use larmorx_fs_surf::globe::{Chart, Globe, Reach, Scale, Turning, Weights, unit};
use larmorx_fs_surf::kind;
use larmorx_fs_surf::map::Map;
use larmorx_fs_surf::shape::{Four, Shape, columns, fours};

use super::literal::{COLUMNS, depth, log, start};
use super::options::{Norm, Options};
use crate::mris_inflate::text;
use crate::mris_sphere::descend::{Descent, Search};
use crate::mris_sphere::{blow, folds};

/// The averages the first movement of all begins with.
const FIRST: i32 = 16_384;
/// The grid of angles about each axis: half a degree a step, from -32 degrees up to 31.5.
const HALF: i32 = 64;
/// The coarse grid's step, and its places on either side of 0; then the steps from a place to its neighbours on either side.
const COARSE: i32 = 15;
const AROUND: i32 = 4;
const STRIDES: [i32; 4] = [8, 4, 2, 1];
/// One vertex of so many ranks the rotations; the low points followed.
const PART: usize = 8;
const FOLLOWED: usize = 8;

/// Whether this engine can do it: recon-all's call or one that only changes its steps, averages, tolerance or features' number.
pub(super) fn ordinary(p: &Process, o: &Options, surface: &Surface, atlas: &Map) -> bool {
    let plain = Options::default();
    let told = [
        "FREESURFER_logSSE",
        "VDIAG1",
        "VDIAG2",
        "MRIS_REGISTER_NEW_BEHAVIOR",
        "NO_SPHERE",
        "FREESUREFER_MRISPblur_old",
        "FREESURFER_MRISrigidBodyAlignGlobal_useOld",
        "FREESURFER_fastApproxAtan2f_use_atanf2",
    ];
    p.mode().fix()
        && !o.weighted
        && o.way == plain.way
        && o.norm == Norm::Mean
        && o.threshold == 0.0
        && o.rings == plain.rings
        && !o.widths_given
        && o.rotate == [0.0; 3]
        && o.transform.is_none()
        && o.fields.is_empty()
        && !(o.mirror || o.inflated || o.no_depth || o.nonmax || o.careful || o.uneven || o.subject)
        && o.scales <= 0
        && o.source.is_none()
        && o.weights.laplacian == 0.0
        && [o.least_angle, o.largest_angle] == [plain.least_angle, plain.largest_angle]
        && o.angles == plain.angles
        && o.jacobian.is_none()
        && o.start.is_none()
        && o.surfaces == 0
        && o.hops == 1
        && o.steps > 0
        && o.scale == plain.scale
        && o.annotation.is_none()
        && o.label.is_none()
        && !o.labels.any()
        && surface.kind != kind::QUADRANGLE
        && surface.ripped.is_none()
        && p.gdiag == 0
        && p.gdiag_no < 0
        && !told.iter().any(|name| p.env.is_set(name))
        && atlas.frames.len() >= 9
        // (the subject's own map always has this size)
        && (atlas.cols, atlas.rows) == (COLUMNS, 2 * COLUMNS)
}

/// A number a vertex less their mean, over their deviation, and FreeSurfer's line about both.
fn normalize(p: &mut Process, v: &mut [f32]) {
    let n = v.len().max(1) as f64;
    let mean = v.iter().map(|&x| f64::from(x)).sum::<f64>() / n;
    let square = |x: f64| x * x;
    let spread = v.iter().map(|&x| square(f64::from(x) - mean)).sum::<f64>() / n;
    let deviation = spread.sqrt();
    let three = |x: f64| text("%2.3f", x);
    p.put_out(
        format!(
            "curvature mean = {}, std = {}\n",
            three(mean),
            three(deviation)
        )
        .as_bytes(),
    );
    for x in v {
        *x = ((f64::from(*x) - mean) / deviation) as f32;
    }
}

/// The outcome: done, not this engine's, or a curvature file that could not be read.
pub(super) enum Outcome {
    Done,
    NotHere,
    Unread,
}

/// A surface on its way.
struct Run<'a> {
    o: &'a Options,
    atlas: &'a Map,
    size: Size,
    threads: usize,
}

/// The registration; the surface's positions are the registered ones when it is done.
pub(super) fn register(
    p: &mut Process,
    surface: &mut Surface,
    original: &Surface,
    atlas: &Map,
    o: &Options,
    threads: usize,
) -> Result<Outcome, Stop> {
    let mesh = surface.mesh.clone();
    let mut at = fours(&surface.position);
    let c = blow::centre(&at);
    for q in &mut at {
        *q = unit([q[0] - c[0], q[1] - c[1], q[2] - c[2], 0.0]);
    }
    if at.iter().flatten().any(|c| !c.is_finite()) {
        return Ok(Outcome::NotHere);
    }
    let mut folded = Shape::new(mesh.clone(), fours(&original.position), threads);
    folded.measure_normals_alone(p);
    // the sphere's own area over the ball's is all the scale there is (the specification's §4.2)
    let on: Vec<Four> = at.iter().map(|q| q.map(|c| c * 100.0)).collect();
    let area = |at: &[Four]| Shape::bare(mesh.clone(), at.to_vec()).measure_face_areas();
    let whole = area(&on).iter().map(|&a| f64::from(a)).sum();
    let scale = Scale::new(100.0, whole);
    let Some(mut globe) = Globe::new(&mesh, &at, &area(&folded.at), scale, threads) else {
        return Ok(Outcome::NotHere);
    };
    let begin = globe.arrangement.order.arranged(&at);
    let count = mesh.faces().len();
    let turned = globe.look_at_all(&begin, &Weights::default()).folded;
    if turned as i64 > i64::from(p.nint(0.8 * count as f64)) {
        return Ok(Outcome::NotHere);
    }
    let near = Reach {
        whole: 1,
        rings: 1,
        each: 0,
        seed: 0,
    };
    let rings = globe.measure(&folded.at, near);
    drop(globe.keep(&rings));
    // the distances' pull is divided by the count of three rings, though one is in use
    globe.mean_neighbours = folded.rings.len() as f64 / mesh.vertices() as f64;
    globe.whole = true;
    start(p, o, surface.hemisphere);
    let run = Run {
        o,
        atlas,
        size: Size {
            cols: atlas.cols,
            rows: atlas.rows,
        },
        threads,
    };
    let mut d = Descent::new(&mut globe, begin);
    d.search = Search::Tens;
    if !run.descend(p, &mut d, surface, &folded)? {
        return Ok(Outcome::Unread);
    }
    let (end, steps) = (d.at, d.steps);
    let mut end = globe.arrangement.order.restored(&end);
    p.put_out(format!("MRISregister() return, current seed {}\n", p.random_seed()).as_bytes());
    p.flush();
    if o.unfold {
        folds::remove(p, &mesh, &mut end, steps);
    }
    for q in &mut end {
        let v = [q[0], q[1], q[2]].map(f64::from);
        let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        let to = v.map(|c| (c / l * 100.0) as f32);
        *q = [to[0], to[1], to[2], 0.0];
    }
    surface.position = columns(&end);
    surface.centre = blow::centre(&end);
    Ok(Outcome::Done)
}

impl Run<'_> {
    /// Both features at every width; false when a curvature file could not be read.
    fn descend(
        &self,
        p: &mut Process,
        d: &mut Descent,
        surface: &Surface,
        folded: &Shape,
    ) -> Result<bool, Stop> {
        let mut w = Weights {
            distance: 5.0,
            parallel: 0.2,
            sharp: 1.0,
            sharpness: 10.0,
            correlation: 1.0,
            ..Weights::default()
        };
        let mut tolerance = self.o.tolerance;
        let features: &[usize] = if self.o.bend { &[1, 2] } else { &[1] };
        for &k in features {
            let Some(own) = self.feature(p, d, surface, folded, k)? else {
                return Ok(false);
            };
            if k == 2 {
                tolerance *= 2.0;
                (w.correlation, w.spring) = (0.05, 0.5);
                let last = self.o.widths[self.o.widths.len() - 1];
                let said = larmorx_fs_surf::energy::Weights {
                    distance: 5.0,
                    parea: 0.2,
                    nonlinear_area: 1.0,
                    correlation: 0.05,
                    spring: 0.5,
                    ..Default::default()
                };
                log(p, self.o, tolerance, &said, last);
            }
            for (i, &sigma) in self.o.widths.iter().enumerate() {
                self.fit(p, d, &own, k, sigma);
                if k == 1 && i == 0 {
                    if !self.o.stay {
                        self.turn(p, d);
                    }
                    self.sweep(p, d, &w, FIRST, tolerance)?;
                }
                self.sweep(p, d, &w, self.o.averages, tolerance)?;
            }
        }
        if d.globe.look_at_all(&d.at, &Weights::default()).folded > 0 {
            let last = Weights {
                distance: w.distance / 100.0,
                parallel: w.parallel / 100.0,
                correlation: w.correlation / 100.0,
                spring: w.spring / 100.0,
                sharp: w.sharp * 100.0,
                ..w
            };
            self.sweep(p, d, &last, 64, 0.1 * tolerance)?;
        }
        Ok(true)
    }

    fn sweep(
        &self,
        p: &mut Process,
        d: &mut Descent,
        w: &Weights,
        from: i32,
        tolerance: f64,
    ) -> Result<(), Stop> {
        d.forget();
        d.sweep(p, w, from, self.o.steps, tolerance)
    }

    /// The sulcal depth, or how the white surface bends, normalized.
    fn feature(
        &self,
        p: &mut Process,
        d: &Descent,
        surface: &Surface,
        folded: &Shape,
        k: usize,
    ) -> Result<Option<Vec<f32>>, Stop> {
        let mut own = if k == 1 {
            let Some(v) = depth(p, surface, self.o, k)? else {
                return Ok(None);
            };
            v
        } else {
            let name = &self.o.original;
            p.put_out(&[format!("{k} Reading ").as_bytes(), &name[..], b"\n"].concat());
            folded.mean_bends(p)?
        };
        normalize(p, &mut own);
        Ok(Some(d.globe.arrangement.order.arranged(&own)))
    }

    /// The map to be fitted at this width.
    fn fit(&self, p: &mut Process, d: &mut Descent, own: &[f32], k: usize, sigma: f32) {
        let (size, threads) = (self.size, self.threads);
        let laid = Laid::new(&d.at, size, threads);
        let mut mine = laid.read(&blur(&laid.gather(own), size, sigma, threads));
        let [mean, variance] =
            [3 * k, 3 * k + 1].map(|f| blur(&self.atlas.frames[f], size, sigma, threads));
        let mut wanted = laid.read(&mean);
        normalize(p, &mut wanted);
        normalize(p, &mut mine);
        let mean = laid.gather(&wanted);
        d.globe.chart = Some(Chart::new(size.cols, &mean, &variance, mine));
        // (a slope is taken over a tenth of the mean distance to either side)
        d.globe.chart_step = 0.1 * d.globe.spacing(&d.at);
    }

    /// The first rotation.
    fn turn(&self, p: &mut Process, d: &mut Descent) {
        let started = Instant::now();
        let minutes = || started.elapsed().as_secs_f64() / 60.0;
        p.put_out(b"Starting MRISrigidBodyAlignGlobal()\nStarting new MRISrigidBodyAlignGlobal_findMinSSE()\n");
        let ([a, b, g], sum) = self.find(d);
        let two = |i: i32| text("%2.2f", f64::from(i) * 0.5);
        p.put_out(
            format!(
                "  new MRISrigidBodyAlignGlobal_findMinSSE min @ ({}, {}, {}) sse = {}, elapsed since starting={} min\n",
                two(a),
                two(b),
                two(g),
                text("%2.1f", sum),
                text("%6.4f", minutes())
            )
            .as_bytes(),
        );
        let of = |i: i32| {
            let x = f64::from(i) * std::f64::consts::PI / 360.0;
            (larmorx_core::math::sin(x), larmorx_core::math::cos(x))
        };
        let ((sa, ca), (sb, cb), (sg, cg)) = (of(a), of(b), of(g));
        for q in &mut d.at {
            let [x, y, z] = [q[0], q[1], q[2]].map(f64::from);
            let (y1, z1) = (y * cg - z * sg, y * sg + z * cg);
            let (x2, z2) = (x * cb - z1 * sb, x * sb + z1 * cb);
            let to = [x2 * ca + y1 * sa, -x2 * sa + y1 * ca, z2].map(|c| c as f32);
            *q = unit([to[0], to[1], to[2], 0.0]);
        }
        d.forget();
        d.steps += 1;
        p.put_out(
            format!(
                "MRISrigidBodyAlignGlobal() done {} min\n",
                text("%6.2f", minutes())
            )
            .as_bytes(),
        );
    }

    /// The angles about z, y and x, in half degrees, that make the sum least, and the sum.
    fn find(&self, d: &Descent) -> ([i32; 3], f64) {
        let chart = d.globe.chart.as_ref().expect("a map");
        let own = chart.own();
        let part = Turning::new(&d.at, own, PART);
        let mut few = Sums::new(chart, &part, self.threads);
        let low = few.low_points();
        let ends: Vec<([i32; 3], f64)> = low.into_iter().map(|at| few.follow(at, 0)).collect();
        // those a part of the vertices cannot tell from the best are followed with all
        let best = ends.iter().map(|e| e.1).fold(f64::INFINITY, f64::min);
        let mut near: Vec<[i32; 3]> = (ends.iter())
            .filter(|e| e.1 <= 1.05 * best)
            .map(|e| e.0)
            .collect();
        near.sort_unstable();
        near.dedup();
        let all = Turning::new(&d.at, own, 1);
        let mut every = Sums::new(chart, &all, self.threads);
        let mut out = ([0; 3], f64::INFINITY);
        for at in near {
            let end = every.follow(at, STRIDES.len() - 1);
            if end.1 < out.1 {
                out = end;
            }
        }
        out
    }
}

/// The sums known so far, by the angles about z, y and x in half degrees.
struct Sums<'a> {
    chart: &'a Chart,
    vertices: &'a Turning,
    threads: usize,
    known: HashMap<[i32; 3], f64>,
}

impl<'a> Sums<'a> {
    fn new(chart: &'a Chart, vertices: &'a Turning, threads: usize) -> Sums<'a> {
        Sums {
            chart,
            vertices,
            threads,
            known: HashMap::new(),
        }
    }

    /// The places on one axis around `c`, `many` on either side.
    fn line(c: i32, stride: i32, many: i32) -> impl Iterator<Item = i32> + Clone {
        (-many..=many)
            .map(move |j| c + j * stride)
            .filter(|i| (-HALF..HALF).contains(i))
    }

    /// The best place of the grid of this stride around `c`.
    fn best(&mut self, c: [i32; 3], stride: i32, many: i32) -> ([i32; 3], f64) {
        let of = |i: i32| f64::from(i) * std::f64::consts::PI / 360.0;
        let mut best = (c, f64::INFINITY);
        for g in Sums::line(c[2], stride, many) {
            for b in Sums::line(c[1], stride, many) {
                let line = Sums::line(c[0], stride, many);
                let new: Vec<i32> = (line.clone())
                    .filter(|&a| !self.known.contains_key(&[a, b, g]))
                    .collect();
                if !new.is_empty() {
                    let a: Vec<f64> = new.iter().map(|&a| of(a)).collect();
                    let turns = [of(b), of(g)];
                    let sums = self.chart.turned(self.vertices, turns, &a, self.threads);
                    for (&a, e) in new.iter().zip(sums) {
                        self.known.insert([a, b, g], e);
                    }
                }
                for a in line {
                    let e = self.known[&[a, b, g]];
                    if e < best.1 {
                        best = ([a, b, g], e);
                    }
                }
            }
        }
        best
    }

    /// The low points of the coarse grid, the lowest first.
    fn low_points(&mut self) -> Vec<[i32; 3]> {
        self.best([0; 3], COARSE, AROUND);
        let mut low: Vec<([i32; 3], f64)> = (self.known.iter())
            .filter(|(at, e)| {
                let near = |k: usize, by: i32| {
                    let mut q = **at;
                    q[k] += by;
                    self.known.get(&q).is_none_or(|x| x >= *e)
                };
                (0..3).all(|k| near(k, COARSE) && near(k, -COARSE))
            })
            .map(|(at, e)| (*at, *e))
            .collect();
        low.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
        low.truncate(FOLLOWED);
        low.into_iter().map(|l| l.0).collect()
    }

    /// From a place on to the best around it, again while it changes, then with the next finer grids from number `from` on.
    fn follow(&mut self, mut at: [i32; 3], from: usize) -> ([i32; 3], f64) {
        let mut e = f64::INFINITY;
        for &stride in &STRIDES[from..] {
            loop {
                let next = self.best(at, stride, 1);
                let moved = next.0 != at;
                (at, e) = next;
                if !moved {
                    break;
                }
            }
        }
        (at, e)
    }
}
