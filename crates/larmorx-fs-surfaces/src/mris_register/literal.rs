// SPDX-License-Identifier: Apache-2.0
//! The registration as the specification words it, operation by operation (`specs/mris_register.md` §3, §4): every option, FreeSurfer's own
//! numbers.

use std::sync::Arc;
use std::time::Instant;

use larmorx_core::defects::{
    FS_1581, FS_1586, FS_1587, FS_1590, FS_1760, FS_1761, FS_1762, FS_2339, FS_2340,
};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::energy::Weights;
use larmorx_fs_surf::fundamental::{median_normalize, normalize};
use larmorx_fs_surf::map::{Blur, Map, Target, sample, warn_off_centre};
use larmorx_fs_surf::shape::{Four, Shape, fours, set};
use larmorx_fs_surf::surface::Values;
use larmorx_fs_surf::{Hemisphere, Surface, positions, values};

use super::held::Wall;
use super::options::{Norm, Options};
use super::{told, turn};
use crate::mris_inflate::inflation::{Fitting, Inflation, Uneven, still};
use crate::mris_inflate::log::Records;
use crate::mris_inflate::text;
use crate::mris_sphere::literal::{Extra, Unfolding, first_settings, settings};
use crate::mris_sphere::options::Options as Steps;

/// The columns of a surface's own map.
pub(super) const COLUMNS: usize = 256;
/// The averages the first movement of all begins with.
const FIRST: i32 = 16_384;

/// A surface on its way over the sphere to an average one.
pub(super) struct Registration<'a> {
    pub(super) o: Options,
    pub(super) surface: &'a Surface,
    pub(super) atlas: Map,
    pub(super) steps: Steps,
    pub(super) shape: Option<Shape>,
    pub(super) extra: Extra,
    /// Where the vertices were before the first movement, in the file's order.
    pub(super) from: Arc<Vec<Four>>,
    /// The settings were told in full.
    pub(super) told: bool,
    /// No movement was made yet.
    pub(super) fresh: bool,
    /// The steps made so far, the energies told.
    pub(super) done: i32,
    pub(super) energies: Option<i32>,
    /// The vertices' last numbers, in the file's order.
    pub(super) numbers: Vec<f32>,
    /// The log and the snapshots (`-w`).
    pub(super) records: Option<Records>,
    /// The medial wall, left out.
    pub(super) wall: Option<&'a Wall>,
}

/// The numbers of a map made of these at the vertices themselves: all that `-nonmax` does.
fn suppressed(p: &mut Process, s: &mut Shape, own: &[f32]) -> Result<Vec<f32>, Stop> {
    p.note(&FS_1586, "each number its own map's, nothing suppressed");
    let there = |v: usize| !s.is_ripped(v);
    let beside = |v: usize| s.rings.within(v, 1).iter().any(|&w| there(w as usize));
    if !(0..s.vertices()).any(|v| there(v) && beside(v)) {
        if p.mode().reproduce() {
            p.note(&FS_2340, "FreeSurfer's crash");
            return Err(Stop::Exit(139));
        }
        p.note(&FS_2340, "the numbers of the map (FreeSurfer crashes)");
    }
    let t = Target {
        radius: s.radius as f32,
        exact: false,
        least: 0.0,
        cols: COLUMNS,
        rows: 2 * COLUMNS,
        mean: Map::of_surface(p, s, own, COLUMNS, 2 * COLUMNS),
        variance: Vec::new(),
    };
    Ok(t.numbers(p, s, own))
}

pub(super) fn norm(p: &mut Process, s: &Shape, o: &Options, v: &mut [f32]) {
    match o.norm {
        Norm::Mean => normalize(p, s, v),
        Norm::Median => median_normalize(p, s, v),
        Norm::No => {}
    }
}

/// The steps' settings, as the shared integration has them.
fn steps(o: &Options) -> Steps {
    Steps {
        averages: o.averages,
        steps: o.steps,
        tolerance: o.tolerance,
        weights: o.weights,
        way: o.way,
        dt: o.dt,
        base_dt: 0.0,
        scale: 0.0,
        momentum: o.momentum,
        increase: o.increase,
        decrease: o.decrease,
        error_ratio: o.error_ratio,
        rings: o.rings,
        each: o.each,
        ..Steps::default()
    }
}

fn extra(o: &Options, sigma: f32) -> Extra {
    Extra {
        sigma: sigma.into(),
        external: o.external,
        flags: o.flags(),
        surfaces: o.surfaces,
    }
}

/// The registration's first lines, about its settings; `hops` the neighbours in use. `again`: told in full before.
pub(super) fn begin(p: &mut Process, o: &Options, hops: i32, side: Hemisphere, again: bool) {
    let six = |v: f32| text("%f", v.into());
    let t = format!(
        "MRISregister() -------\nmax_passes = {} \nmin_degrees = {} \nmax_degrees = {} \nnangles = {} \n",
        o.passes,
        six(o.least_angle),
        six(o.largest_angle),
        o.angles
    ) + &if again {
        first_settings(p, &steps(o), &o.weights, hops, extra(o, 0.0))
    } else {
        settings(p, &steps(o), hops, side, extra(o, 0.0))
    };
    p.put_out(t.as_bytes());
    // (each stream in FreeSurfer's order when both go into one log)
    p.flush();
    p.put_out(b"--------------------\n");
}

/// The first lines of a registration over the first ring, on both streams.
pub(super) fn start(p: &mut Process, o: &Options, side: Hemisphere) {
    begin(p, o, 1, side, false);
    log(p, o, o.tolerance, &o.weights, 0.0);
}

/// The settings reported once more, as they are now.
pub(super) fn log(p: &mut Process, o: &Options, tolerance: f64, w: &Weights, sigma: f32) {
    let mut steps = steps(o);
    steps.tolerance = tolerance;
    let t = first_settings(p, &steps, w, 1, extra(o, sigma));
    p.put_err(t.as_bytes());
}

/// Curvature file number `k`, in the file's order; none after a message.
pub(super) fn depth(
    p: &mut Process,
    surface: &Surface,
    o: &Options,
    k: usize,
) -> Result<Option<Vec<f32>>, Stop> {
    let name = o.curvature[k].as_deref().unwrap_or_default();
    let file = [surface.hemisphere.prefix(), name].concat();
    p.put_out(&[format!("{k} Reading ").as_bytes(), &file[..], b"\n"].concat());
    let mut v = Values::none(surface.mesh.vertices());
    if values::read_values(p, surface, &file, &mut v)? != 0 {
        let t = [
            b"MRISregister: could not read curvature file '",
            &file[..],
            b"'\n",
        ]
        .concat();
        p.error_printf(p.gerror, &t);
        return Ok(None);
    }
    Ok(Some(v.curvature))
}

/// The first and the last of the features compared one after the other (0: the inflated surface's curvature, 1: the depth, 2: the
/// curvature); the last below the first: none.
fn features(o: &Options) -> [i32; 2] {
    let first = match o {
        _ if o.no_depth => 2,
        _ if o.inflated => 0,
        _ => 1,
    };
    let mut last = 2;
    if o.surfaces > 0 {
        last = last.min(o.surfaces - 1);
    }
    if !o.bend {
        // (without the depth there is nothing left)
        last = last.min(if o.no_depth { 1 } else { first });
    }
    [first, last]
}

/// The frames of the average brain's map that a registration reads: a feature's mean and its variance, three frames a feature. (Fields have
/// their own places, looked at where they are read.)
pub(super) fn frames_needed(o: &Options) -> usize {
    if !o.fields.is_empty() {
        return 0;
    }
    let of = |o: &Options| match features(o) {
        [first, last] if first <= last => 3 * last as usize + 2,
        _ => 0,
    };
    if o.scales <= 0 {
        return of(o);
    }
    // (the scales' rounds, then the curvature alone)
    let rounds = Options {
        bend: false,
        ..o.clone()
    };
    let end = Options {
        bend: true,
        no_depth: true,
        ..o.clone()
    };
    of(&rounds).max(of(&end))
}

impl<'a> Registration<'a> {
    pub fn new(
        shape: Shape,
        o: &Options,
        surface: &'a Surface,
        atlas: Map,
        wall: Option<&'a Wall>,
    ) -> Registration<'a> {
        Registration {
            steps: steps(o),
            extra: extra(o, 0.0),
            o: o.clone(),
            from: Arc::new(fours(&surface.position)),
            told: false,
            fresh: true,
            done: 0,
            energies: None,
            numbers: Vec::new(),
            surface,
            atlas,
            shape: Some(shape),
            records: None,
            wall,
        }
    }

    /// The registration; false when a curvature file could not be read, after a message.
    /// `listed`: the faces were turned, and the neighbours no longer stand in their order.
    pub fn run(&mut self, p: &mut Process, listed: bool) -> Result<bool, Stop> {
        if self.o.uneven {
            p.note(
                &FS_1762,
                "the distances' pull weighs the same everywhere, only their error does not",
            );
            if !(self.o.stay || self.o.no_depth) {
                p.note(&FS_1761, "nothing written past a list's end");
            }
        }
        let fine = if !self.o.fields.is_empty() {
            self.by_fields(p)?
        } else if self.o.scales > 0 {
            self.by_scales(p, listed)?
        } else {
            self.once(p, listed)?
        };
        if !fine {
            return Ok(false);
        }
        if self.o.unfold {
            let s = self.shape.take().expect("the surface");
            let steps = self.steps.clone();
            let mut run = Inflation::on_the_way(p, s);
            run.records = self.records.take();
            let mut u = Unfolding::new(run, &steps, self.surface.hemisphere);
            u.run.done = self.done;
            u.smooth_folds(p)?;
            self.shape = Some(u.run.shape);
        }
        Ok(true)
    }

    /// `-multi_scale` (§5): the distances weigh less and less, first those of the nearest neighbours, then those over ten rings; the
    /// curvature last.
    fn by_scales(&mut self, p: &mut Process, listed: bool) -> Result<bool, Stop> {
        let given = self.o.clone();
        let (n, weight) = (given.scales, given.weights.distance);
        let of = |k: i32| (f64::from(weight) * 5f64.powi(n - 1 - k)) as f32;
        let six = |w: f32| text("%2.3f", w.into());
        (self.o.bend, self.o.flat) = (false, true);
        for k in 0..n {
            let l = of(k);
            p.put_out(
                format!(
                    "*************** round {k}, l_dist = {} **************\n",
                    six(l)
                )
                .as_bytes(),
            );
            self.o.weights.distance = l;
            if !self.once(p, listed)? {
                return Ok(false);
            }
            (self.o.stay, self.o.inflated) = (true, false);
        }
        p.put_out(b"**** starting 2nd epoch, with long-range distances *****\n");
        for k in 1..n {
            let l = of(k);
            p.put_out(
                format!("*********** round {k}, l_dist = {} *************\n", six(l)).as_bytes(),
            );
            self.o.weights.distance = l;
            (self.o.rings, self.o.each) = (10, 10);
            if !self.once(p, listed)? {
                return Ok(false);
            }
        }
        p.put_out(b"****** final curvature registration ***************\n");
        (self.o.bend, self.o.no_depth) = (true, true);
        (self.o.rings, self.o.each) = (given.rings, given.each);
        self.once(p, listed)
    }

    /// Neighbours far away drawn on the original surface, whose distances are kept as well (`-vnum`).
    pub(super) fn reach(&self, p: &mut Process, s: &mut Shape) -> Result<(), Stop> {
        let o = &self.o;
        if o.rings <= 3 {
            return Ok(());
        }
        p.put_out(b"sampling long-range distances\n");
        if o.rings >= 200 {
            p.note(&FS_1587, "an error (FreeSurfer writes past its lists)");
            let t = format!(
                "mris_register: distances over {} rings (199 at most)",
                o.rings
            );
            p.error_exit(codes::BAD_PARM, t.as_bytes())?;
            return Err(Stop::Exit(1));
        }
        p.note(
            &FS_1760,
            "each distance in its own place (FreeSurfer writes over others)",
        );
        s.save(p, set::TEMPORARY)?;
        s.back(p, set::ORIGINAL)?;
        s.measure(p)?;
        let counts: Vec<i32> = (0..=o.rings)
            .map(|r| if r > 1 { o.each } else { 0 })
            .collect();
        s.sample_distances(p, &counts, o.rings)?;
        s.back(p, set::TEMPORARY)?;
        s.measure(p)
    }

    /// One registration.
    fn once(&mut self, p: &mut Process, listed: bool) -> Result<bool, Stop> {
        let o = self.o.clone();
        let began = Instant::now();
        (self.steps, self.extra) = (steps(&o), extra(&o, 0.0));
        let mut s = self.shape.take().expect("the surface");
        begin(p, &o, s.hops, self.surface.hemisphere, self.told);
        self.told = true;
        // the distances' pull is divided by the count of three rings, though one is in use
        s.set_hops(p, 3)?;
        let mean = s.mean_neighbours;
        s.reset_hops(p, 1)?;
        self.reach(p, &mut s)?;
        let settings = first_settings(p, &self.steps, &o.weights, s.hops, self.extra);
        p.put_err(settings.as_bytes());
        if o.no_depth {
            p.put_err(b"will not use the sulcal depth map\nwill not rigidly align the surface\n");
        }
        let [first, last] = features(&o);
        // (without a feature nothing divides the distances' pull but the ring that is in use)
        if first <= last && !p.env.is_set("MRIS_REGISTER_NEW_BEHAVIOR") {
            s.mean_neighbours = mean;
        }
        let (steps, run) = self.ready(p, s);
        let mut u = Unfolding::new(run, &steps, self.surface.hemisphere);
        (u.flat, u.run.careful, u.run.done) = (o.flat, o.careful, self.done);
        u.run.told = self.energies;
        u.run.labels = o.labels.clone();
        let told = u.told(p);
        if !told {
            (u.run.shape.angle, u.run.shape.original_angle) = (None, None);
        }
        // (a careful step moves one vertex after the other, in the file's order)
        if !listed && p.gdiag_no < 0 && !o.careful && !told {
            u.arrange();
        }
        self.from = Arc::new(u.arranged(&fours(&self.surface.position)));
        self.open_log(p, &mut u, &settings)?;
        let mut blur = Blur::default();
        'surfaces: for k in first..=last {
            let Some(mut feature) = self.feature(p, &mut u, k)? else {
                return Ok(false);
            };
            self.tell_feature(p, &mut u, k as usize);
            let kept = (u.run.weights, u.run.averages, u.run.tolerance);
            if k == 0 {
                u.run.averages = u.run.averages.max(256);
                u.run.weights.correlation /= 3.0;
            } else if k == 2 && o.bend {
                u.run.tolerance *= 2.0;
                u.run.weights.correlation /= 20.0;
                u.run.weights.spring = 0.5;
            }
            if k != 1 {
                self.tell(p, &mut u);
            }
            let widths = self.widths(p);
            // (looked for again when the depth follows the inflated surface)
            let mut stay = o.stay || o.no_depth || k == 2;
            for (i, sigma) in widths.into_iter().enumerate() {
                self.extra.sigma = sigma.into();
                self.tell_width(p, &mut u, sigma);
                self.fit(p, &mut u, &mut blur, k as usize, sigma, &feature)?;
                let first = i == 0 && (k != 2 || o.no_depth);
                self.write_width(p, &mut u, k as usize, sigma, first)?;
                // (a ripped vertex keeps the number of the width before)
                let own = &u.run.fitting.as_ref().expect("a target").own;
                for v in (0..own.len()).filter(|&v| u.run.shape.is_ripped(v)) {
                    feature[v] = own[v];
                }
                if !stay {
                    stay = true;
                    self.turn(p, &mut u, k as usize)?;
                    if o.steps == 0 {
                        break 'surfaces;
                    }
                }
                u.run.moving = still(&u.run.shape);
                if self.fresh {
                    self.fresh = false;
                    self.before_round(p, &mut u, FIRST);
                    self.round(p, &mut u, FIRST, k)?;
                }
                let from = u.run.averages;
                self.before_round(p, &mut u, from);
                self.round(p, &mut u, from, k)?;
            }
            if k == 0 {
                (u.run.weights, u.run.averages, u.run.tolerance) = kept;
            }
            if o.steps == 0 {
                break;
            }
        }
        if u.run.shape.faces_inside_out() > 0 {
            if u.run.fitting.is_none() && u.run.weights.correlation != 0.0 {
                if p.mode().reproduce() {
                    p.note(&FS_2339, "FreeSurfer's crash");
                    return Err(Stop::Exit(139));
                }
                p.note(
                    &FS_2339,
                    "the folds taken out without a map (FreeSurfer crashes)",
                );
            }
            let w = &mut u.run.weights;
            u.run.tolerance *= 0.1;
            w.nonlinear_area *= 100.0;
            w.parea /= 100.0;
            // (FreeSurfer keeps it as a float)
            w.spring = f64::from((w.spring / 100.0) as f32);
            w.correlation /= 100.0;
            w.distance /= 100.0;
            u.log("removing remaining folds...\n");
            told::aloud(p, "\nRemoving remaining folds...\n");
            u.sweep(p, 64, false)?;
        }
        p.put_out(format!("MRISregister() return, current seed {}\n", p.random_seed()).as_bytes());
        p.flush();
        self.after(p, &mut u, began);
        self.records = u.run.records.take();
        (self.done, self.energies) = (u.run.done, u.run.told);
        if let Some(f) = u.run.fitting.take() {
            self.numbers = u
                .order()
                .map_or_else(|| f.own.clone(), |o| o.restored(&f.own));
        }
        self.shape = Some(u.run.shape.restored());
        Ok(true)
    }

    /// The registered surface, and the numbers its vertices are left with.
    pub fn finish(mut self, p: &mut Process) -> Result<(Shape, Vec<f32>), Stop> {
        let mut s = self.shape.take().expect("the surface");
        s.measure(p)?;
        Ok((s, self.numbers))
    }

    /// The lines about the settings as they are now.
    fn tell(&self, p: &mut Process, u: &mut Unfolding) {
        let t = self.settings_now(p, u);
        p.put_err(t.as_bytes());
        u.log(&t);
    }

    /// The settings' two lines as they are now.
    pub(super) fn settings_now(&self, p: &Process, u: &Unfolding) -> String {
        let mut steps = self.steps.clone();
        (steps.tolerance, steps.averages) = (u.run.tolerance, u.run.averages);
        first_settings(p, &steps, &u.run.weights, u.run.shape.hops, self.extra)
    }

    /// The integration of a surface, with the log when there is one; its steps' settings.
    pub(super) fn ready(&mut self, p: &Process, s: Shape) -> (Steps, Inflation) {
        let mut run = Inflation::on_the_way(p, s);
        run.records = self.records.take();
        self.steps.shown = Unfolding::show(p);
        (self.steps.clone(), run)
    }

    /// The widths of the maps' blur; FreeSurfer forgets those it was given after the first.
    fn widths(&self, p: &mut Process) -> Vec<f32> {
        let given = &self.o.widths;
        if !self.o.widths_given {
            return given.clone();
        }
        if p.mode().reproduce() {
            p.note(&FS_1581, "FreeSurfer's own widths after the first");
            let own = [4.0, 2.0, 1.0, 0.5];
            let first = if self.fresh { given[0] } else { own[0] };
            return [&[first][..], &own[1..]].concat();
        }
        p.note(
            &FS_1581,
            "every width that was given (FreeSurfer goes on with its own)",
        );
        given.clone()
    }

    /// Feature `k` of the surface, one number a vertex, normalized; none after a message.
    fn feature(
        &self,
        p: &mut Process,
        u: &mut Unfolding,
        k: i32,
    ) -> Result<Option<Vec<f32>>, Stop> {
        if self.o.curvature[k as usize].is_some() {
            let Some(v) = depth(p, self.surface, &self.o, k as usize)? else {
                return Ok(None);
            };
            let mut v = u.arranged(&v);
            norm(p, &u.run.shape, &self.o, &mut v);
            if self.o.nonmax {
                v = suppressed(p, &mut u.run.shape, &v)?;
            }
            let t = self.o.threshold;
            if t > 0.0 {
                for (i, x) in v.iter_mut().enumerate() {
                    if !u.run.shape.is_ripped(i) {
                        *x = f32::from(i8::from(*x > t) - i8::from(*x < -t));
                    }
                }
            }
            return Ok(Some(v));
        }
        let name = &self.o.original;
        p.put_out(&[format!("{k} Reading ").as_bytes(), &name[..], b"\n"].concat());
        let mut other = self.surface.clone();
        if positions::read_vertex_positions(p, &mut other, name)? != 0 {
            let t = [
                b"MRISregister: could not read surface file ",
                &name[..],
                b"\n",
            ]
            .concat();
            p.error_printf(p.gerror, &t);
            return Ok(None);
        }
        // (a ripped vertex keeps the number it had)
        let before = u.run.fitting.as_ref().map(|f| f.own.clone());
        let kept = || (!self.numbers.is_empty()).then(|| u.arranged(&self.numbers));
        let before = before.or_else(kept);
        let v = u.elsewhere(p, &fours(&other.position), |p, s| {
            let mut v = s.curvatures(p)?.map(|c| c.mean).unwrap_or_default();
            for i in (0..v.len()).filter(|&i| s.is_ripped(i)) {
                v[i] = before.as_ref().map_or(0.0, |b| b[i]);
            }
            norm(p, s, &self.o, &mut v);
            // (its map is made at the other surface's places)
            if self.o.nonmax {
                suppressed(p, s, &v)
            } else {
                Ok(v)
            }
        })?;
        Ok(Some(v))
    }

    /// The maps of a width: the surface's own numbers blurred, and the average's as this surface samples them.
    fn fit(
        &self,
        p: &mut Process,
        u: &mut Unfolding,
        blur: &mut Blur,
        k: usize,
        sigma: f32,
        own: &[f32],
    ) -> Result<(), Stop> {
        let s = &mut u.run.shape;
        let threads = s.threads;
        let map = |frame: Vec<f32>, cols: usize| Map {
            cols,
            rows: frame.len() / cols,
            frames: vec![frame],
        };
        let mine = Map::of_surface(p, s, own, COLUMNS, 2 * COLUMNS);
        let mine = map(blur.blur(p, &mine, COLUMNS, sigma, threads), COLUMNS);
        let cols = self.atlas.cols;
        let [mean, variance] =
            [3 * k, 3 * k + 1].map(|f| blur.blur(p, &self.atlas.frames[f], cols, sigma, threads));
        let mean = map(mean, cols);
        let mut wanted = sample(p, s, &mean, 0);
        norm(p, s, &self.o, &mut wanted);
        let mean = Map::of_surface(p, s, &wanted, cols, self.atlas.rows);
        let mut own = sample(p, s, &mine, 0);
        norm(p, s, &self.o, &mut own);
        // (FreeSurfer makes a map of these too, which nobody reads: its warnings are what is left)
        warn_off_centre(p, s);
        let before = u.run.fitting.take().and_then(|f| f.uneven);
        let new = || Uneven::new(own.len());
        let uneven = self.o.uneven.then(|| before.unwrap_or_else(new));
        u.run.fitting = Some(Fitting {
            target: Target {
                radius: u.run.shape.radius as f32,
                exact: false,
                least: 0.0,
                cols,
                rows: self.atlas.rows,
                mean,
                variance,
            },
            own,
            parts: Vec::new(),
            from: self.from.clone(),
            uneven,
        });
        Ok(())
    }

    /// The first rotation, looked for and made.
    fn turn(&mut self, p: &mut Process, u: &mut Unfolding, k: usize) -> Result<(), Stop> {
        let started = Instant::now();
        let minutes = || started.elapsed().as_secs_f64() / 60.0;
        self.before_turn(p, u)?;
        told::both(p, u, "finding optimal rigid alignment\n");
        p.put_out(b"Starting MRISrigidBodyAlignGlobal()\n");
        let range = [self.o.least_angle, self.o.largest_angle];
        let set = |name: &str| {
            let name = format!("FREESURFER_MRISrigidBodyAlignGlobal_use{name}");
            p.env.is_set(&name)
        };
        let (old, new) = (set("Old"), set("New"));
        let mut found = ([0f64; 3], 0f64);
        let named = |p: &mut Process, which: &str, (angles, sum): ([f64; 3], f64)| {
            let [a, b, g] = angles.map(|a| text("%2.2f", turn::degrees(a)));
            let t = format!(
                "  {which} MRISrigidBodyAlignGlobal_findMinSSE min @ ({a}, {b}, {g}) sse = {}, elapsed since starting={} min\n",
                text("%2.1f", sum),
                text("%6.4f", minutes())
            );
            p.put_out(t.as_bytes());
        };
        if new || !old {
            p.put_out(b"Starting new MRISrigidBodyAlignGlobal_findMinSSE()\n");
            let f = u.run.fitting.as_ref().expect("a target");
            let (angles, sum) = turn::find(
                p,
                &u.run.shape,
                &f.target,
                &f.own,
                range,
                self.o.angles,
                &self.o.labels,
            )?;
            found = (angles.map(f64::from), sum);
            named(p, "new", found);
        }
        if old {
            p.put_out(b"Starting old MRISrigidBodyAlignGlobal_findMinSSE()\n");
            found = turn::older(p, u, range, self.o.angles, started)?;
            named(p, "old", found);
        }
        let turn = found.0.map(|a| a as f32);
        let [a, b, g] = turn;
        u.run.shape.rotate(p, a, b, g);
        p.put_out(
            format!(
                "MRISrigidBodyAlignGlobal() done {} min\n",
                text("%6.2f", minutes())
            )
            .as_bytes(),
        );
        if !old {
            u.run.done += 1;
        }
        self.tell_turn(p, u, k, turn, found.1)?;
        self.from = Arc::new(u.run.shape.at.clone());
        u.run.fitting.as_mut().expect("a target").from = self.from.clone();
        Ok(())
    }

    /// Integrations from `from` averages down, a quarter each time, to none; the inflated surface's end at 256.
    fn round(&self, p: &mut Process, u: &mut Unfolding, from: i32, k: i32) -> Result<(), Stop> {
        if k != 0 {
            return u.sweep(p, from, false);
        }
        let mut a = from;
        loop {
            u.once(p, a)?;
            if a == 256 {
                return Ok(());
            }
            if a / 4 < 256 {
                p.note(
                    &FS_1590,
                    "the last round is the last with at least 256 averages (FreeSurfer's never end)",
                );
                return Ok(());
            }
            a /= 4;
        }
    }
}

impl Unfolding<'_> {
    /// A number a vertex in this shape's order.
    fn arranged<T: Copy>(&self, v: &[T]) -> Vec<T> {
        self.order().map_or_else(|| v.to_vec(), |o| o.arranged(v))
    }

    /// What there is to say of the surface at other places (in the file's order), over the neighbours of three rings; the surface as it was.
    pub(super) fn elsewhere(
        &mut self,
        p: &mut Process,
        at: &[Four],
        say: impl FnOnce(&mut Process, &mut Shape) -> Result<Vec<f32>, Stop>,
    ) -> Result<Vec<f32>, Stop> {
        let at = self.order().map_or_else(|| at.to_vec(), |o| o.arranged(at));
        let s = &mut self.run.shape;
        let (mean, hops) = (s.mean_neighbours, s.hops);
        s.save(p, set::TEMPORARY)?;
        s.place(at);
        s.measure(p)?;
        s.set_hops(p, s.hops_known)?;
        let said = say(p, s)?;
        s.back(p, set::TEMPORARY)?;
        s.reset_hops(p, hops)?;
        s.mean_neighbours = mean;
        s.measure(p)?;
        Ok(said)
    }
}
