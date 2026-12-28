// SPDX-License-Identifier: Apache-2.0
//! The unfolding as the specification words it, operation by operation (`specs/mris_sphere.md` §2 to §10): every option, on any surface,
//! FreeSurfer's own numbers. recon-all's calls and those like them take the globe ([`super::spread`]), which is many times as fast and
//! lands as near to FreeSurfer's sphere as FreeSurfer's seeds do to each other.

use std::sync::Arc;
use std::time::Instant;

use larmorx_core::defects::{FS_1534, FS_1536, FS_1882, FS_2197};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop, sse};
use larmorx_fs_surf::areas::AreaWeights;
use larmorx_fs_surf::energy::Weights;
use larmorx_fs_surf::mesh::Order;
use larmorx_fs_surf::shape::{Four, set};
use larmorx_fs_surf::{Hemisphere, Mesh};

use super::options::{Options, Way};
use crate::mris_inflate::inflation::{Inflation, still};
use crate::mris_inflate::text;

/// `|v| < FLT_EPSILON`.
pub(super) fn none(v: f64) -> bool {
    v.abs() < f64::from(f32::EPSILON)
}

/// `(x, y, z)`.
fn point(a: [f64; 3]) -> String {
    let [x, y, z] = a.map(|c| text("%2.3f", c));
    format!("({x}, {y}, {z})")
}

/// `-expand` as FreeSurfer runs it (§3a, FS-1536): its steps are no number, so the program crashes at the inflation's first step or never
/// ends.
fn expand(p: &mut Process, averages: i32) -> Result<(), Stop> {
    p.note(&FS_1536, "FreeSurfer's numbers");
    if averages < 1 {
        return Err(Stop::Exit(139));
    }
    let rounds = (f64::from(averages).log2() + 2.0) as i32;
    let n = i32::MIN;
    p.put_out(
        format!("MRISexpandSurface, use_thick 0, mri_dtrans 0\nnrounds = {rounds}\n***************** integrating with averages = {averages}, niter = {n}, l_spring = 0.000 ***********************\n")
            .as_bytes(),
    );
    p.error_exit(
        codes::BAD_LOOP,
        b"mris_sphere: -expand with -iavgs of 1 or more: FreeSurfer makes 2^31 steps here",
    )
}

/// The expansion without its steps (§3a, the default): where every vertex would go, `by` mm along its normal, is told and written; the
/// surface as it is becomes the one whose distances are kept.
fn targets(p: &mut Process, run: &mut Inflation, averages: i32, by: f64) -> Result<(), Stop> {
    p.note(
        &FS_1536,
        "no expansion step (FreeSurfer's count of them is no number: it crashes or never ends)",
    );
    p.put_out(b"MRISexpandSurface, use_thick 0, mri_dtrans 0\n");
    run.shape.set_original();
    if run.done == 0 {
        run.snapshot(p, 0)?;
    }
    run.moving = still(&run.shape);
    let rounds = (f64::from(averages).log2() + 2.0) as i32;
    p.put_out(format!("nrounds = {rounds}\n").as_bytes());
    run.write_targets(p, by as f32)?;
    if averages >= 1 {
        run.weights.spring = 0.0;
    }
    let mut a = averages;
    loop {
        let l = text("%2.3f", run.weights.spring);
        p.put_out(
            format!("***************** integrating with averages = {a}, niter = 0, l_spring = {l} ***********************\n")
                .as_bytes(),
        );
        if a <= 0 {
            break;
        }
        a /= 2;
    }
    p.put_out(b"\n");
    Ok(())
}

/// The inflation before the unfolding (§3): blown up towards a sphere of 200 mm, then as large as the sphere wanted.
pub(super) fn inflate(
    p: &mut Process,
    run: &mut Inflation,
    o: &Options,
    radius: f64,
) -> Result<(), Stop> {
    p.put_err(b"inflating...\n");
    let i = &o.inflating;
    run.shape.move_centre([0.0; 3]);
    run.weights = i.weights;
    run.steps = i.steps;
    run.averages = i.averages;
    run.tolerance = i.tolerance;
    run.dt = i.dt;
    run.momentum = 0.9;
    run.radius = 200.0;
    run.target = 0.0;
    run.weights.sharpness = 10.0;
    run.shape.save(p, set::CANONICAL)?;
    if i.expansion > 0.0 {
        if o.shown && run.records.is_some() {
            if p.mode().reproduce() {
                p.note(&FS_1882, "FreeSurfer's crash");
                return Err(Stop::Exit(139));
            }
            p.note(
                &FS_1882,
                "no line in a log that is not open yet (FreeSurfer crashes)",
            );
        }
        if p.mode().reproduce() {
            expand(p, i.averages)?;
        } else {
            targets(p, run, i.averages, radius / 2.0)?;
        }
        run.expansion = i.expansion;
    }
    run.shape.move_centre([0.0; 3]);
    run.make_sphere(p)?;
    if i.expansion > 0.0 {
        run.expansion = 0.0;
        run.steps = (f64::from(run.steps) + 0.1 * f64::from(i.steps)) as i32;
        // (the first one's averages are used up)
        run.averages = 0;
        run.make_sphere(p)?;
    }
    run.shape.scale_around_centre([(radius / 200.0) as f32; 3]);
    run.depth.fill(0.0);
    run.shape.reset_hops(p, o.hops)
}

/// A surface on its way over the sphere.
pub(crate) struct Unfolding<'a> {
    pub run: Inflation,
    pub(super) o: &'a Options,
    side: Hemisphere,
    way: Way,
    /// The order the vertices are numbered in, when it is not the file's.
    order: Option<Arc<Order>>,
    /// The step of an integration by momentum, which `-adaptive` changes.
    pub(super) dt: f64,
    /// The tolerance is the same for every number of averages.
    pub flat: bool,
    /// The energy last told, and when it began.
    pub(super) last: Option<f64>,
    pub(super) began: Instant,
}

/// The number of every ring's vertices wanted, by the ring.
fn wanted(o: &Options, hops: i32) -> Vec<i32> {
    let rings = o.rings.clamp(0, 200);
    (0..=rings)
        .map(|r| if r > hops { o.each } else { 0 })
        .collect()
}

/// What the lines about the settings say beside the options (`mris_register` sets them).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Extra {
    /// The width of the maps' blur, pixels.
    pub sigma: f64,
    /// The weight of the labels (`l_extern`).
    pub external: f64,
    /// The settings' bits: 16 the last curvature, 32 no first rotation, 256 no sulcal depth, 512 the inflated surface.
    pub flags: u32,
    /// The surfaces used end before this one.
    pub surfaces: i32,
}

/// The first lines about the settings (`specs/mris_inflate.md` §7).
pub(crate) fn first_settings(p: &Process, o: &Options, w: &Weights, hops: i32, x: Extra) -> String {
    let host = p.env.get("HOST").unwrap_or(b"unknown");
    let host = String::from_utf8_lossy(&host[..host.len().min(5)]).into_owned();
    let mut t = format!(
        "tol={}, sigma={}, host={host:>5}, nav={}, nbrs={hops}",
        text("%2.1e", o.tolerance),
        text("%2.1f", x.sigma),
        o.averages
    );
    for (name, w) in [
        ("area", f64::from(w.area)),
        ("extern", x.external),
        ("parea", w.parea.into()),
        ("nlarea", w.nonlinear_area.into()),
        ("nldist", w.nonlinear_distance.into()),
        ("angle", w.angle.into()),
        ("corr", w.correlation.into()),
        ("spring", w.spring),
        ("tspring", w.tangential_spring),
        ("dist", w.distance.into()),
        ("curv", w.curvature),
    ] {
        if !none(w) {
            t += &format!(", l_{name}={}", text("%2.3f", w));
        }
    }
    // (kept as doubles, shown as floats)
    let two = |v: f64| text("%2.2f", f64::from(v as f32));
    let moving = format!("mom={}, dt={}", two(o.momentum), two(o.dt));
    t + &match o.way {
        Way::Line => "\nusing quadratic fit line minimization\n".to_owned(),
        Way::Search => "\nusing binary search line minimization\n".to_owned(),
        Way::Momentum => format!("\n{moving}\n"),
        Way::Adaptive => format!(
            "\n{moving}, base_dt={}, dt_inc={}, dt_dec={}, err_rat={}\n",
            text("%2.3f", f64::from(o.base_dt as f32)),
            two(o.increase),
            two(o.decrease),
            two(o.error_ratio)
        ),
    }
}

/// The lines about the settings.
pub(crate) fn settings(p: &Process, o: &Options, hops: i32, side: Hemisphere, x: Extra) -> String {
    let mut t = first_settings(p, o, &o.weights, hops, x);
    let six = |v: f64| text("%f", f64::from(v as f32));
    let bit = |b: u32| x.flags & b;
    t += "complete_dist_mat 0\nrms 0\nsmooth_averages 0\nremove_neg 0\nico_order 0\nwhich_surface 0\n";
    t += "target_radius 0.000000\nnfields 0\n";
    t += &format!("scale {}\ndesired_rms_height -1.000000\n", six(o.scale));
    t += &format!(
        "momentum {}\nnbhd_size {}\nmax_nbrs {}\nniterations {}\nnsurfaces {}\nSURFACES 3\nflags {} ({:x})\nuse curv {}\nno sulc {}\nno rigid align {}\n",
        six(o.momentum),
        o.rings,
        o.each,
        o.steps,
        x.surfaces,
        x.flags,
        x.flags,
        bit(16),
        bit(256),
        bit(32)
    );
    t + &format!(
        "mris->nsize {hops}\nmris->hemisphere {}\nrandomSeed {}\n\n",
        side.code(),
        p.random_seed()
    )
}

impl<'a> Unfolding<'a> {
    pub fn new(mut run: Inflation, o: &'a Options, side: Hemisphere) -> Unfolding<'a> {
        run.weights = o.weights;
        run.weights.sharpness = 10.0;
        run.tolerance = o.tolerance;
        run.averages = o.averages;
        run.steps = o.steps;
        run.momentum = o.momentum;
        run.project = true;
        if o.weights.angle == 0.0 && run.records.is_none() && !o.shown {
            // (nobody asks for the angles: the projections need not turn their signs)
            (run.shape.angle, run.shape.original_angle) = (None, None);
        }
        Unfolding {
            run,
            o,
            side,
            way: o.way,
            order: None,
            dt: o.dt,
            flat: false,
            last: None,
            began: Instant::now(),
        }
    }

    /// The vertices numbered along a curve from here on, near ones near in memory: every number stays the same. For a surface whose
    /// neighbours stand in the faces' order, when nobody asks for a vertex by its number.
    pub fn arrange(&mut self) {
        let run = &mut self.run;
        let order = Arc::new(run.shape.mesh.arrangement(&run.shape.at).order.clone());
        run.moving = order.arranged(&run.moving);
        run.depth = order.arranged(&run.depth);
        run.shape = run.shape.arranged(order.clone());
        self.order = Some(order);
    }

    /// The vertices in the file's order, and the faces when they were turned.
    pub fn finish(self) -> (Vec<Four>, Option<Arc<Mesh>>) {
        let s = self.run.shape;
        match self.order {
            Some(order) => (order.restored(&s.at), None),
            None => (s.at, Some(s.mesh)),
        }
    }

    /// The step's gradient (§5, an integration's step 3).
    fn gradient(&mut self, p: &mut Process, averages: i32) -> Result<Vec<Four>, Stop> {
        let mut d = still(&self.run.shape);
        if let Some(u) = self.run.fitting.as_mut().and_then(|f| f.uneven.as_mut()) {
            u.change(&self.run.shape, &self.run.weights);
        }
        let (s, w, watch) = (&self.run.shape, self.run.weights, &mut self.run.watch);
        s.pull_to_distances_sharply(p, &mut d, w.nonlinear_distance);
        if let Some(v) = watch.of(s).filter(|_| !none(w.nonlinear_distance.into())) {
            let [a, b, c, _] = d[v].map(|c| text("%2.3f", c.into()));
            p.put_out(format!("v {v}, distance term: ({a}, {b}, {c})\n").as_bytes());
        }
        s.pull_to_distances(&mut d, w.distance);
        watch.distances(p, s, &d, w.distance)?;
        let areas = AreaWeights {
            area: w.area,
            parallel: w.parea,
            angle: w.angle,
            nonlinear: w.nonlinear_area,
            sharpness: w.sharpness,
        };
        s.pull_to_areas_sharply(p, &mut d, &areas);
        s.pull_to_areas(p, &mut d, &areas);
        if let Some(f) = &self.run.fitting {
            let more = f.uneven.as_ref().map(|u| &u.share[..]);
            f.target.pull(p, s, &f.own, w.correlation, more, &mut d)?;
            f.pull_to_parts(p, s, &mut d)?;
            s.pull_to_even_moves(&mut d, &f.from, w.laplacian);
        }
        watch.averaged(p, s, &mut d, averages);
        s.springs(&mut d, w.spring);
        watch.springs(p, s, w.spring, false);
        s.tangential_springs(&mut d, w.tangential_spring);
        s.curvature_term(p, &mut d, w.curvature)?;
        watch.curvature(p, s, w.curvature)?;
        Ok(d)
    }

    /// The surface back on its sphere, and measured.
    fn settle(&mut self, p: &mut Process) -> Result<(), Stop> {
        // (a map's slope is taken over a tenth of the mean distance)
        let fitting = self.run.fitting.is_some();
        let distances = fitting || self.run.needs_distances();
        self.run.shape.project_back_to_measure();
        self.run.shape.measure_for_steps(p, distances)?;
        if fitting {
            self.run.shape.measure_mean_distance();
        }
        Ok(())
    }

    fn by_momentum(&mut self, p: &mut Process, d: &[Four], averages: i32) -> f64 {
        let run = &mut self.run;
        let (dt, momentum) = (self.dt as f32, run.momentum as f32);
        let time = f64::from(dt) * f64::from(averages.saturating_add(1)).sqrt();
        let (s, last) = (&mut run.shape, &mut run.moving);
        run.watch.moving(p, s, d, last, time, momentum);
        s.momentum_step(d, last, dt, momentum, averages);
        // (an adaptive step looks at the energy before the next measures: the old areas with the new signs)
        s.project_back();
        time
    }

    /// `-lm`: the longest power of ten that does not raise the energy, then on by it while the energy falls.
    fn by_search(&mut self, p: &mut Process, d: &[Four]) -> Result<f64, Stop> {
        let s = &self.run.shape;
        let (mut most, mut sum, mut n) = (0f64, 0f64, 0i32);
        for v in s.in_file_order() {
            if s.is_ripped(v) {
                continue;
            }
            let d = &d[v];
            let q = f64::from(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            sum += q;
            n += i32::from(!none(q));
            most = if q > most { q } else { most };
        }
        if none(most) {
            return Ok(0.0);
        }
        let mean = sum / f64::from(n as f32);
        let longest = f64::from(122f32 / 10.0) / mean;
        let shortest = 0.001 / mean;
        let mut lowest = self.run.energy(p)?;
        let start = lowest;
        let mut first = 0.0;
        let mut t = shortest;
        while t < longest {
            let e = self.run.energy_at(p, d, t)?;
            if e <= lowest {
                (first, lowest) = (t, e);
            }
            t *= 10.0;
        }
        if none(first) {
            first = shortest / 10.0;
            self.run.energy_at(p, d, first)?;
        }
        let (mut total, mut t, mut growing) = (0.0, first, true);
        lowest = start;
        loop {
            let before = self.run.shape.at.clone();
            self.run.step_along(d, t);
            self.settle(p)?;
            let e = self.run.energy(p)?;
            if e <= lowest {
                lowest = e;
                // (the bound is `mris_sphere`'s, whose sphere is an ellipsoid to FreeSurfer; `mris_register`'s is not)
                if self.run.fitting.is_none() && total + t > longest {
                    growing = false;
                }
                total += t;
            } else {
                self.run.shape.place(before);
                self.settle(p)?;
                growing = false;
            }
            if total + t >= 10.0 * first {
                growing = false;
            }
            t = if growing { 2.0 * t } else { t / 2.0 };
            // (the first is made however short it is)
            if t < shortest {
                break;
            }
        }
        Ok(total)
    }

    /// `-adaptive`: a step by momentum, undone when the energy grew too much.
    fn by_trial(&mut self, p: &mut Process, d: &[Four], averages: i32) -> Result<f64, Stop> {
        let before = self.run.energy(p)?;
        let kept = self.run.shape.at.clone();
        let made = self.by_momentum(p, d, averages);
        if p.mode().fix() {
            // (the distances are made with them: nothing to crash on)
            p.note(
                &FS_2197,
                "a step judged by the moved surface's measures (FreeSurfer: by the areas before it)",
            );
            self.run.shape.measure_for_steps(p, true)?;
        } else {
            p.note(
                &FS_2197,
                "a step judged by the areas before it, as in FreeSurfer",
            );
        }
        let crashes = self.run.weights.distance != 0.0 || self.run.weights.spring != 0.0;
        if crashes {
            // (the step forgets the distances; the nonlinear term does without them)
            if p.mode().reproduce() {
                p.note(&FS_1534, "FreeSurfer's crash");
                return Err(Stop::Exit(139));
            }
            p.note(
                &FS_1534,
                "the distances computed before they are asked for (FreeSurfer crashes)",
            );
        }
        let after = self.run.energy(p)?;
        if after > before {
            self.run.moving = still(&self.run.shape);
            self.dt = (self.dt * self.o.decrease).max(self.o.base_dt);
            if after / before > self.o.error_ratio {
                if Unfolding::show(p) {
                    let by = text("%2.0f", f64::from(after as f32) / before * 100.0);
                    let t = format!("sse increased by {by}%, undoing time step...\n");
                    p.put_out(t.as_bytes());
                }
                if self.dt > self.o.base_dt {
                    self.dt = self.o.base_dt;
                }
                self.run.shape.place(kept);
                self.run.shape.project_back_to_measure();
            }
        } else {
            self.dt *= self.o.increase;
        }
        Ok(made)
    }

    /// `MRISintegrate`: at most `most` steps at `averages` averages; how many were made.
    fn integrate(&mut self, p: &mut Process, averages: i32, most: i32) -> Result<i32, Stop> {
        let first = self.run.done;
        let least = if self.flat {
            self.run.tolerance
        } else {
            self.run.tolerance * (f64::from(averages + 1) / 1024.0).sqrt()
        };
        if Unfolding::show(p) {
            let tol = text("%2.3e", least);
            p.put_out(format!("integrating with navgs={averages} and tol={tol}\n").as_bytes());
        }
        self.settle(p)?;
        let mut e = self.run.energy(p)?;
        if first == 0 {
            self.status(p, 0.0, Some(e), averages)?;
            self.run.snapshot(p, 0)?;
        }
        let run = &self.run;
        run.watch.begins(p, &run.shape, &run.depth);
        let (mut small, mut all_small) = (0i32, 0f64);
        let mut t = first;
        while t < first.saturating_add(most) {
            let d = self.gradient(p, averages)?;
            let made = match self.way {
                Way::Line => self.run.line_step(p, &d)?,
                Way::Search => self.by_search(p, &d)?,
                Way::Momentum => self.by_momentum(p, &d, averages),
                Way::Adaptive => self.by_trial(p, &d, averages)?,
            };
            self.settle(p)?;
            let next = self.run.energy(p)?;
            t += 1;
            if self.told(p) {
                self.run.done = t;
                self.status(p, made, Some(next), averages)?;
                self.run.done = first;
                self.run.snapshot(p, t)?;
            }
            let falls = (e - next) / e;
            if !none(e) && falls < least {
                small += 1;
                all_small += 1.0;
                if small > 50_000 || all_small > 15_000.0 {
                    break;
                }
            } else {
                small = 0;
                all_small = (all_small - 0.25).max(0.0);
            }
            // (adaptive steps go on whether the energy falls or not)
            let settled = self.way != Way::Adaptive && 100.0 * (e - next) / next < least;
            if none(next) || settled || none(made) {
                break;
            }
            e = next;
        }
        if self.run.known.is_none() {
            self.run.energy(p)?;
        }
        Ok(t - first)
    }

    /// The order the vertices are numbered in, when it is not the file's.
    pub fn order(&self) -> Option<&Order> {
        self.order.as_deref()
    }

    /// One integration at `averages` averages, its steps counted.
    pub fn once(&mut self, p: &mut Process, averages: i32) -> Result<(), Stop> {
        self.run.done += self.integrate(p, averages, self.run.steps)?;
        Ok(())
    }

    /// The settings told, then the averages from `from` down to none.
    fn epoch(&mut self, p: &mut Process, from: i32, quick: bool) -> Result<(), Stop> {
        let given = std::mem::replace(&mut self.run.averages, from);
        self.tell_settings(p, true);
        if self.told(p) {
            self.tell_ratio(p);
        }
        self.run.averages = given;
        self.sweep(p, from, quick)
    }

    /// The averages from `from` down to none, a quarter each time.
    pub fn sweep(&mut self, p: &mut Process, from: i32, quick: bool) -> Result<(), Stop> {
        let mut a = from;
        loop {
            let steps = self.run.steps;
            self.run.done += self.integrate(p, a, steps)?;
            let way = self.way;
            if quick && a > 0 && matches!(way, Way::Line | Way::Search) {
                p.put_out(b"taking momentum steps...\n");
                self.way = Way::Momentum;
                self.run.done += self.integrate(p, a, 10)?;
                self.way = way;
                self.run.done += self.integrate(p, a, steps)?;
            }
            if a == 0 {
                return Ok(());
            }
            a /= 4;
        }
    }

    /// §9: the folds taken out with hardly a weight on the distances, then more and more of it.
    fn flatten(
        &mut self,
        p: &mut Process,
        averages: i32,
        steps: i32,
        tolerance: f64,
    ) -> Result<(), Stop> {
        if self.told(p) {
            let given = std::mem::replace(&mut self.run.averages, averages);
            let kept = std::mem::replace(&mut self.run.tolerance, tolerance);
            self.open(p, "mrisRemoveNegativeArea", 2017)?;
            self.tell_settings(p, false);
            (self.run.averages, self.run.tolerance) = (given, kept);
        }
        let t = &self.run.shape.totals;
        let share = 100.0 * t.negative_area / (t.negative_area + t.area);
        if share <= 0.005 {
            return Ok(());
        }
        let kept = (self.run.weights, self.run.tolerance, self.run.steps);
        let w = &mut self.run.weights;
        // (the area's weight, else the sharp penalty's, else the area's for a parallel one, else the springs')
        let sharp = none(w.area.into()) && !none(w.nonlinear_area.into());
        let folded = !sharp && (!none(w.area.into()) || !none(w.parea.into()));
        (w.area, w.parea, w.nonlinear_area, w.spring, w.distance) = (0.0, 0.0, 0.0, 0.0, 0.0);
        if folded {
            w.area = 1.0;
        } else if sharp {
            w.nonlinear_area = 1.0;
        } else {
            w.spring = 1.0;
        }
        (self.run.tolerance, self.run.steps) = (tolerance, steps);
        for distance in [1e-6f32, 1e-5, 1e-3, 1e-2, 1e-1] {
            self.run.weights.distance = distance;
            self.tell_ratio(p);
            self.sweep(p, averages, false)?;
        }
        let nonlinear_area = self.run.weights.nonlinear_area;
        (self.run.weights, self.run.tolerance, self.run.steps) = kept;
        if sharp {
            self.run.weights.nonlinear_area = nonlinear_area;
        }
        Ok(())
    }

    fn distance_error(&mut self, p: &mut Process) -> Result<String, Stop> {
        if self.run.shape.distance.values().is_none() {
            // (no step asked for them)
            self.run.shape.measure_distances(p)?;
        }
        let e = self.run.shape.percent_distance_error(p)?;
        Ok(text("%2.2f", f64::from(e as f32)))
    }

    /// Neighbours far away drawn on the original surface (`MRISsampleDistances`), and the surface where it was.
    fn sample(&mut self, p: &mut Process, counts: &[i32], quick: bool) -> Result<(), Stop> {
        if Unfolding::show(p) {
            p.put_out(b"resampling long-range distances");
        }
        let s = &mut self.run.shape;
        s.save(p, set::TEMPORARY)?;
        s.back(p, set::ORIGINAL)?;
        // (the quick unfolding has read no original surface: every vertex at 0)
        if !quick {
            s.measure(p)?;
        }
        s.sample_distances(p, counts, self.o.rings)?;
        s.back(p, set::TEMPORARY)?;
        if !quick {
            s.measure(p)?;
        }
        self.run.moving = still(&self.run.shape);
        Ok(())
    }

    /// §7: the unfolding of a surface whose distances are to be kept.
    pub fn unfold(&mut self, p: &mut Process) -> Result<(), Stop> {
        p.put_out(format!("MRISunfold() max_passes = {} -------\n", self.o.passes).as_bytes());
        let hops = self.run.shape.hops;
        let t = if self.run.listed {
            first_settings(p, self.o, &self.o.weights, hops, Extra::default())
        } else {
            settings(p, self.o, hops, self.side, Extra::default())
        };
        p.put_out(t.as_bytes());
        p.put_out(b"--------------------\n");
        if self.run.quadrangles {
            self.run.shape.remove_triangle_links(p);
        }
        // (the same rings for every pass, though more neighbours are in use after the first)
        let counts = wanted(self.o, self.run.shape.hops);
        if self.told(p) {
            self.open(p, "MRISunfold", 2321)?;
            self.tell_settings(p, true);
            self.tell_rings(p, &counts);
        }
        for pass in 1..=self.o.passes {
            self.sample(p, &counts, false)?;
            p.put_out(b"  mrisRemoveNegativeArea()\n");
            p.flush();
            self.flatten(p, self.o.averages, self.o.steps.min(30), 0.5)?;
            let sharp = !none(self.run.weights.nonlinear_area.into());
            for (epoch, distance, area) in [(1, 0.1f32, 1f32), (2, 1.0, 1.0)] {
                let e = self.distance_error(p)?;
                p.put_out(
                    format!("pass {pass}: epoch {epoch} of 3 starting distance error %{e}\n")
                        .as_bytes(),
                );
                self.log(&format!(
                    "pass {}: epoch {epoch} of 3 starting distance error %{e}\n",
                    pass - 1
                ));
                let w = &mut self.run.weights;
                (w.distance, w.angle) = (distance, 0.0);
                if sharp {
                    w.nonlinear_area = area;
                } else {
                    w.area = area;
                }
                self.epoch(p, self.o.averages, false)?;
            }
            let w = &mut self.run.weights;
            w.distance = 1.0;
            if sharp {
                w.nonlinear_area = 0.1;
            } else {
                w.area = 0.1;
            }
            // (its value is told alone)
            if self.run.known.is_none() {
                self.run.energy(p)?;
            }
        }
        let e = self.distance_error(p)?;
        p.put_out(
            format!("unfolding complete - removing small folds...\nstarting distance error %{e}\n")
                .as_bytes(),
        );
        self.log(&format!("starting distance error %{e}\n"));
        let w = &mut self.run.weights;
        (w.nonlinear_area, w.area, w.distance, w.angle) = (1.0, 0.0, 0.1, 0.0);
        let s = &mut self.run.shape;
        s.take_all_as_near();
        p.put_out(b"removing remaining folds...\n");
        let mean = s.mean_neighbours;
        s.reset_hops(p, 1)?;
        if !p.env.is_set("MRIS_SPHERE_NEW_BEHAVIOR") {
            s.mean_neighbours = mean;
        }
        self.flatten(p, self.o.averages.min(32), self.o.steps, 0.01)?;
        self.run.shape.reset_hops(p, 3)?;
        let e = self.distance_error(p)?;
        p.put_out(format!("final distance error %{e}\n").as_bytes());
        self.run.shape.project_back();
        self.tell_end(p, &e)?;
        if let Some(r) = &mut self.run.records {
            r.close();
        }
        p.put_out(format!("MRISunfold() return, current seed {}\n", p.random_seed()).as_bytes());
        Ok(())
    }

    /// The quick unfolding's first lines: how even the vertices and faces lie.
    pub fn tell_tessellation(&mut self, p: &mut Process) -> Result<(), Stop> {
        self.run.shape.measure(p)?;
        let s = &self.run.shape;
        let t = &s.totals;
        let by = f64::from(t.original_area / t.area);
        let there = (0..s.face.len()).filter(|&f| !s.is_face_ripped(f));
        let areas: Vec<f64> = there.map(|f| f64::from(s.face[f][3]) * by).collect();
        super::tell_tessellation(p, &s.rings, &s.at, &areas);
        Ok(())
    }

    /// §6: the quick unfolding, which looks at folded faces alone.
    pub fn unfold_quickly(&mut self, p: &mut Process) -> Result<(), Stop> {
        if self.run.quadrangles {
            self.run.shape.remove_triangle_links(p);
        }
        let w = &self.run.weights;
        let small = |w: f32| f64::from(w).abs() < 1e-15;
        if !(small(w.distance) && small(w.nonlinear_distance)) && self.o.rings > self.run.shape.hops
        {
            let counts = wanted(self.o, self.run.shape.hops);
            self.sample(p, &counts, true)?;
        }
        if self.told(p) {
            self.open(p, "MRISquickSphere", 2622)?;
            self.tell_settings(p, true);
        }
        let averages = self.o.averages;
        self.run.tolerance = self.o.tolerance * 1024.0 / f64::from(averages + 1).sqrt();
        for (epoch, sharpness) in [10f64, 40.0, 160.0, 640.0].into_iter().enumerate() {
            self.run.weights.sharpness = sharpness;
            let mut pass = 0;
            loop {
                pass += 1;
                let before = self.run.energy(p)?;
                p.put_out(
                    format!(
                        "epoch {} (K={}), pass {pass}, starting sse = {}\n",
                        epoch + 1,
                        text("%2.1f", sharpness),
                        text("%2.2f", before)
                    )
                    .as_bytes(),
                );
                let first = self.run.done;
                self.epoch(p, averages, true)?;
                let after = self.run.energy(p)?;
                let made = self.run.done - first;
                // (0 / 0 is printed with x86-64's sign on every processor)
                let less = sse::sub64(before, after);
                let falls = sse::div64(less, before);
                let each = sse::div64(less, sse::mul64(before, f64::from(made)));
                p.put_out(
                    format!(
                        "pass {pass} complete, delta sse/iter = {}/{made} = {}\n",
                        text("%2.2f", falls),
                        text("%2.5f", each)
                    )
                    .as_bytes(),
                );
                let more = each > self.run.tolerance;
                if !more {
                    break;
                }
            }
        }
        self.run.weights.sharpness = 10.0;
        let e = self.distance_error(p)?;
        p.put_out(format!("final distance error %{e}\n").as_bytes());
        self.run.shape.project_back();
        self.tell_end(p, &e)?;
        Ok(())
    }

    /// §10: every corner of a folded face to the middle of its neighbours, until none is folded.
    pub fn smooth_folds(&mut self, p: &mut Process) -> Result<(), Stop> {
        const STEPS: i32 = 1000;
        let start = self.run.done;
        if let Some(r) = &mut self.run.records {
            r.open(p, false, "MRISremoveOverlapWithSmoothing", 0)?;
        }
        let mut folded = self.run.shape.faces_inside_out();
        let peak = p.vm_peak();
        p.put_out(
            format!("-01: dt=0.0000, {folded:3} negative triangles  VmPeak {peak}\n").as_bytes(),
        );
        let (mut dt, mut wide, mut t) = (0.99f64, 0, start);
        // (the first count is no step's: the steps are counted from the program's first)
        let (mut fewest, mut found, mut widened) = (folded, 0, 0);
        let mut same = 0;
        let mut left = vec![false; self.run.shape.vertices()];
        while folded > 0 {
            if t % 100 == 0 {
                let step = text("%2.4f", dt);
                self.log(&format!("{t:03}: dt={step}, {folded} negative triangles\n"));
            }
            p.put_out(
                format!(
                    "{t:03}: dt={}, {folded:3} negative triangles\n",
                    text("%2.4f", dt)
                )
                .as_bytes(),
            );
            self.smooth_once(p, dt, wide, &mut left)?;
            t += 1;
            // (nobody looks at the distances any more)
            self.run.shape.project_back_to_measure();
            self.run.shape.measure_for_steps(p, false)?;
            let last = folded;
            folded = self.run.shape.faces_inside_out();
            same = if folded == last { same + 1 } else { 0 };
            let mut widen = false;
            if folded < fewest {
                (fewest, found) = (folded, t);
            } else {
                if (t - found) % 10 == 0 && dt > 0.01 {
                    dt *= 0.95;
                } else {
                    widen = t - found > 50 && t - widened > 25;
                }
                if t - found > STEPS {
                    p.put_out(b"terminating loop due to lack of progress\n");
                    break;
                }
            }
            if (widen || same > 26) && wide == 0 {
                (wide, dt, widened) = (1, 0.99, t);
                p.put_out(b"expanding nbhd size to 1\n");
            }
            if t - start > STEPS {
                break;
            }
        }
        if folded > 0 {
            p.put_out(format!("{t:03}: {folded} negative triangles\n").as_bytes());
        }
        if let Some(r) = &mut self.run.records {
            r.close();
        }
        self.run.done = t + start;
        Ok(())
    }

    /// One step of it: the corners, and `wide` rings around them. `left`: the ripped vertices that were a corner once. Nothing takes their
    /// mark away again (`specs/freesurfer-surfio.md` §99.2), and the rings go out from them too.
    fn smooth_once(
        &mut self,
        p: &mut Process,
        dt: f64,
        wide: i32,
        left: &mut [bool],
    ) -> Result<(), Stop> {
        self.run.shape.measure_for_steps(p, false)?;
        let s = &self.run.shape;
        let n = s.vertices();
        let mut marked = left.to_vec();
        for (f, q) in s.mesh.faces().iter().enumerate() {
            if s.face[f][3] < 0.0 {
                for &v in q {
                    marked[v as usize] = true;
                }
            }
        }
        if s.any_ripped() {
            for (v, left) in left.iter_mut().enumerate() {
                *left = marked[v] && s.is_ripped(v);
            }
        }
        for _ in 0..wide {
            let beside = |v: usize| s.rings.within(v, 1).iter().any(|&w| marked[w as usize]);
            marked = (0..n)
                .map(|v| marked[v] || !s.is_ripped(v) && beside(v))
                .collect();
        }
        let watched = self.run.watch.of(s);
        let mut at = s.at.clone();
        for v in (0..n).filter(|&v| marked[v] && !s.is_ripped(v)) {
            let q = s.at[v].map(f64::from);
            let (mut sum, mut count) = ([0f64; 3], 0);
            for &w in s.rings.within(v, 1) {
                if !s.is_ripped(w as usize) {
                    let r = s.at[w as usize].map(f64::from);
                    let off: [f64; 3] = std::array::from_fn(|k| r[k] - q[k]);
                    sum = std::array::from_fn(|k| sum[k] + off[k]);
                    count += 1;
                    if watched == Some(v) {
                        let off = point(off);
                        p.put_out(format!("v {v} --> {w} spring term:         {off}\n").as_bytes());
                    }
                }
            }
            if count > 0 {
                sum = sum.map(|c| c / f64::from(count));
            }
            if watched == Some(v) {
                let mean = point(sum);
                p.put_out(format!("v {v} spring term:         {mean}\n").as_bytes());
            }
            let d = sum.map(|c| c as f32);
            for k in 0..3 {
                at[v][k] = (q[k] + f64::from(d[k]) * dt) as f32;
            }
        }
        self.run.shape.place(at);
        Ok(())
    }
}
