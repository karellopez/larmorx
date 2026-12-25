// SPDX-License-Identifier: Apache-2.0
//! `mri_segreg` (`specs/mri_segreg.md`): a volume registered to a subject's anatomy by the border of the white matter.
//!
//! [`program`] follows FreeSurfer's steps. [`options`] reads the command line; [`points`] makes the vertices' points; [`image`]
//! holds the volume as the search reads it; [`cost`] evaluates sixteen vertices at a time and adds them up in FreeSurfer's order;
//! [`evaluate`] turns parameters into a registration; [`search`] holds the searches; [`report`] what is written.

mod annotation;
mod cost;
mod evaluate;
mod image;
mod options;
mod points;
mod report;
mod search;
mod tanh;

use larmorx_core::defects::{
    FS_1925, FS_1931, FS_1932, FS_1933, FS_1934, FS_1939, FS_2024, FS_2050, FS_2051,
};
use larmorx_fs_core::io::regfile::RegisterInfo;
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::mri::lta::lta_type;
use larmorx_fs_core::romp::thread_count;
use larmorx_fs_core::volume::{Dst, VolOut};
use larmorx_fs_core::{Process, Stop};

use cost::{Measures, Reading, Vertices};
use evaluate::{Ground, Parameters, RADIANS, START, Shift, Slow, product};
use image::Image;
use options::{CUBIC, NEAREST, Options, SINC, parse};
use points::{NAMES, Side, chosen, path};
use report::{File, Text, create, save, save_values, text, unwritten};
use search::Search;

const PROGRAM: &str = "mri_segreg";
const HELP: &[u8] = include_bytes!("help.txt");
/// The end of FreeSurfer's program by a crash.
const CRASHED: Stop = Stop::Exit(139);

/// The program.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let mut o = parse(p, argv, HELP)?;
    checked(p, &o)?;
    let turns = random_moves(p, &mut o)?;
    let mut run = Run::begin(p, &o, argv, turns)?;
    let ended = run.go();
    if !matches!(ended, Err(Stop::Exit(134 | 139))) {
        run.sum.flush();
    }
    ended
}

/// §1's checks after all options.
fn checked(p: &mut Process, o: &Options) -> Result<(), Stop> {
    let mut refuse = |t: &str| {
        p.put_out(t.as_bytes());
        Err(Stop::Exit(1))
    };
    if o.subjects.is_none() {
        return refuse("ERROR: SUBJECTS_DIR undefined.\n");
    }
    if o.mov.is_none() {
        return refuse("ERROR: No mov volume supplied.\n");
    }
    if o.start.is_none() && !o.from_header {
        return refuse("ERROR: need --reg or --regheader.\n");
    }
    if o.out_reg.is_none() {
        return refuse("ERROR: need --out-reg.\n");
    }
    if o.interp < 0 {
        let name = options::lossy(&o.interp_name).into_owned();
        return refuse(&format!(
            "ERROR: interpolation method {name} unrecognized\n       legal values are nearest, trilin, and sinc\n"
        ));
    }
    if !(1..=3).contains(&o.vsm_axis.unsigned_abs()) {
        let axis = o.vsm_axis;
        return refuse(&format!("ERROR: pedir={axis}, must be +/-1, +/-2, +/-3\n"));
    }
    Ok(())
}

/// The seed, and the random changes of the registration; the turns in radians.
fn random_moves(p: &mut Process, o: &mut Options) -> Result<[f64; 3], Stop> {
    let uses = o.drawn != [false; 2] || o.noise.is_some();
    let clock = if uses { p.pdf_tod_seed() as i64 } else { 1 };
    let mut seed = clock;
    if o.seed_given {
        seed = o.seed;
        if uses {
            let reproduce = p.mode().reproduce();
            let told = ["the seed given", "the clock's seed, whatever --seed says"];
            p.note(&FS_1925, told[usize::from(reproduce)]);
            seed = if reproduce { clock } else { seed };
        }
    } else {
        o.seed = clock;
    }
    p.srand48(seed);
    let mut uniform = |max: f64| 2.0 * max * (p.drand48_state().drand48() - 0.5);
    if o.drawn[0] {
        o.rotation = std::array::from_fn(|_| uniform(o.random_rotation));
    }
    if o.drawn[1] {
        o.shift = std::array::from_fn(|_| uniform(o.random_shift));
    }
    Ok(o.rotation.map(|d| d * RADIANS))
}

struct Run<'a> {
    p: &'a mut Process,
    o: &'a Options,
    sum: File,
    turns: [f64; 3],
    threads: usize,
    /// The first costs per vertex, once they were computed.
    first_values: Option<[Vec<f32>; 2]>,
}

/// A number for every vertex of each hemisphere, 0 where it does not count.
struct PerVertex {
    cost: [Vec<f32>; 2],
    contrast: [Vec<f32>; 2],
}

/// The hemispheres used, by their places.
fn used(o: &Options) -> impl Iterator<Item = usize> + use<> {
    let sides = o.sides;
    (0..2).filter(move |&k| sides[k])
}

/// What the start-up leaves.
struct Ready {
    ground: Ground,
    /// The voxel-shift map.
    map: Option<Mri>,
    sides: [Side; 2],
    /// The registration given, before `--rot` and its like.
    given: Matrix,
    target: Mri,
    target_name: Vec<u8>,
    volume_name: Vec<u8>,
}

impl<'a> Run<'a> {
    fn begin(
        p: &'a mut Process,
        o: &'a Options,
        argv: &[Vec<u8>],
        turns: [f64; 3],
    ) -> Result<Run<'a>, Stop> {
        let t = report::settings(p, o, argv, turns);
        p.put_out(&t.0);
        p.put_out(b"Input reg\n");
        let start = o.start.as_ref().and_then(|s| s.matrix.as_ref());
        p.matrix_print(Some(false), start, 5);
        p.flush();
        p.put_out(b"\n");
        let name = match (&o.summary, &o.out_reg) {
            (Some(n), _) => n.clone(),
            (None, n) => [n.as_deref().unwrap_or_default(), b".sum"].concat(),
        };
        let mut sum = create(p, &name)?;
        sum.write(&t.0);
        sum.write(b"Input reg\n");
        match start {
            Some(m) => sum.write(&text().matrix(m).0),
            None => {
                p.matrix_print(Some(false), None, 5);
            }
        }
        sum.write(b"\n");
        sum.flush();
        p.flush();
        let threads = thread_count(p.env.get("OMP_NUM_THREADS"));
        Ok(Run {
            p,
            o,
            sum,
            turns,
            threads,
            first_values: None,
        })
    }

    fn say(&mut self, t: &str) {
        self.p.put_out(t.as_bytes());
    }

    /// The same text on standard output and in the summary.
    fn both(&mut self, t: &Text) {
        self.p.put_out(&t.0);
        self.sum.write(&t.0);
    }

    fn go(&mut self) -> Result<i32, Stop> {
        let mut ready = self.start()?;
        self.sampled()?;
        if self.o.profile {
            return self.profile(&mut ready);
        }
        self.search(&mut ready)
    }

    /// A subsampling of no vertex or backwards (FS-2050).
    fn sampled(&mut self) -> Result<(), Stop> {
        let o = self.o;
        if o.every > 0 && (!o.grid || o.grid_every > 0) {
            return Ok(());
        }
        if o.every < 0 && self.p.mode().reproduce() {
            self.p.note(&FS_2050, "FreeSurfer's crash");
            return Err(CRASHED);
        }
        self.p.note(&FS_2050, "an error: every 0th vertex");
        self.p
            .put_err(b"ERROR: the vertices of a subsampling must be 1 or more apart\n");
        Err(Stop::Exit(1))
    }

    /// §2 and §3: everything read before the search.
    fn start(&mut self) -> Result<Ready, Stop> {
        let o = self.o;
        let shift_map = match &o.vsm {
            None => None,
            Some(name) => {
                self.say("Loading vsm\n");
                let mut m = self.p.mri_read_whole(name)?.ok_or(Stop::Exit(1))?;
                if o.vsm_scale != 1.0 {
                    let t = text().numbers(b"Multiplying VSM by scale %g\n", &[o.vsm_scale]);
                    self.p.put_out(&t.0);
                    self.p
                        .mri_scalar_mul(&mut m, Dst::Src, o.vsm_scale as f32)?;
                }
                Some(m)
            }
        };
        self.say("Loading mov\n");
        let name = o.mov.clone().unwrap_or_default();
        let mut mov = self.p.mri_read_whole(&name)?.ok_or(Stop::Exit(1))?;
        if o.abs {
            self.say("Computing abs\n");
            absolute(self.p, &mut mov)?;
        }
        self.say(&format!("ExcludeZeroVoxels {}\n", i32::from(!o.zeros)));
        let file = o
            .target
            .clone()
            .unwrap_or_else(|| path(o, &[b"mri", b"orig.mgz"]));
        self.p
            .put_out(&[b"Reading in targ vol ", &file[..], b"\n"].concat());
        let kind = larmorx_fs_core::io::format::ftype::UNKNOWN;
        let target = self.p.mri_read_header(&file, kind)?.ok_or(Stop::Exit(1))?;
        let given = if o.from_header {
            self.say("Computing registration based on scanner-to-scanner\n");
            self.p.tkreg_from_native(&target.geom, &mov.geom, None)?
        } else {
            o.start.as_ref().and_then(|s| s.matrix.clone())
        };
        let given = given.ok_or(Stop::Exit(1))?;
        let start = self.moved(&given)?;
        if mov.nframes > 1 {
            mov = self.frame(mov)?;
        }
        if let Some(fwhm) = o.fwhm {
            let gstd = fwhm / larmorx_core::math::log(256.0).sqrt();
            let t = text()
                .numbers(b"Smoothing input by fwhm=%lf, ", &[fwhm])
                .numbers(b"gstd=%lf\n", &[gstd]);
            self.p.put_out(&t.0);
            if gstd != 0.0 {
                self.p
                    .mri_gaussian_smooth(&mut mov, gstd, 1, Dst::Src, self.threads)?;
            }
        }
        let sides = points::read(self.p, o)?;
        if let Some(sd) = o.noise {
            self.noise(&mut mov, sd)?;
        }
        let k = self.p.vox2ras_tkreg(&mov.geom)?;
        let to_voxels = match self.p.matrix_inverse(Some(&k), None)? {
            Returned::New(m) => m,
            _ => return Err(Stop::Exit(1)),
        };
        let slow = match o.interp {
            SINC => Some(Slow::Sinc),
            CUBIC => {
                let mut quiet = Process::silent(self.p.env.clone(), self.p.mode());
                Some(Slow::Cubic(Box::new(quiet.mri_to_bspline(&mov, None, 3)?)))
            }
            _ => None,
        };
        let shift = match &shift_map {
            None => None,
            Some(m) => Some(Shift {
                map: Image::new(m),
                axis: o.vsm_axis.unsigned_abs() as usize - 1,
                sign: o.vsm_axis.signum() as f32,
                then: self.map_transform()?,
            }),
        };
        let ground = Ground {
            image: Image::new(&mov),
            reading: if o.interp == NEAREST {
                Reading::Nearest
            } else {
                Reading::Linear
            },
            slow,
            shift,
            penalty: o.penalty(),
            targets: o.targets.is_some(),
            to_voxels,
            start,
            parameters: evaluate::parameters(self.p, o.parameters)?,
            readings: 2 * o.sides.iter().filter(|&&s| s).count(),
            volume: mov,
        };
        Ok(Ready {
            ground,
            map: shift_map,
            sides,
            given,
            target,
            target_name: file,
            volume_name: name,
        })
    }

    /// `--vsm-reg`'s transform from voxels to voxels.
    fn map_transform(&mut self) -> Result<Option<Matrix>, Stop> {
        let Some(given) = &self.o.vsm_reg else {
            return Ok(None);
        };
        let mut lta = given.clone();
        self.p
            .lta_change_type(&mut lta, lta_type::LINEAR_VOX_TO_VOX)?;
        Ok(lta.xforms.first().and_then(|t| t.m_l.clone()))
    }

    /// `--rot`, `--trans`, `--scale`, `--shear`: the registration changed.
    fn moved(&mut self, given: &Matrix) -> Result<Matrix, Stop> {
        let o = self.o;
        if o.changed == [false; 4] {
            return Ok(given.clone());
        }
        self.say("Applying Pre Transform to input reg\n");
        let mut m = given.clone();
        let turn = self.p.mri_angles2_rot_mat(self.turns)?;
        let steps = [
            ("Rot:", "Rot:", turn),
            (
                "Trans Mtx:",
                "After Trans:",
                evaluate::shift_matrix(o.shift),
            ),
            (
                "Scale Mtx:",
                "After Scale:",
                evaluate::scale_matrix(o.scale),
            ),
            (
                "Shear Mtx:",
                "After Shear:",
                evaluate::shear_matrix(o.shear),
            ),
        ];
        for ((name, after, step), _) in steps.into_iter().zip(o.changed).filter(|s| s.1) {
            m = product(&step, &m);
            let shown = |name| text().words(name).words(b"\n").matrix(&step);
            self.p.put_out(&shown(name).0);
            self.sum.write(&shown(after).0);
        }
        self.p
            .put_out(&text().words(b"New input reg:\n").matrix(&m).0);
        Ok(m)
    }

    /// One frame of a volume of several.
    fn frame(&mut self, mut mov: Mri) -> Result<Mri, Stop> {
        let f = if self.o.middle {
            // (the frame nearest to the middle)
            self.p.nint(f64::from(mov.nframes / 2))
        } else {
            self.o.frame
        };
        self.say(&format!("Extracting frame {f}\n"));
        if f < 0 || f >= mov.nframes {
            if self.p.mode().reproduce() {
                self.say("ERROR: fMRIframe: frame >= nframes\n");
                points::read(self.p, self.o)?;
                self.p.note(&FS_1939, "FreeSurfer's crash");
                return Err(CRASHED);
            }
            self.p.note(&FS_1939, "an error");
            let t = format!(
                "ERROR: --frame {f}: the volume has {} frames\n",
                mov.nframes
            );
            self.p.put_err(t.as_bytes());
            return Err(Stop::Exit(1));
        }
        match self.p.mri_copy_frames(&mut mov, Dst::New, f, f, 0)? {
            VolOut::New(m) => Ok(m),
            _ => Err(Stop::Exit(1)),
        }
    }

    /// `--noise`: a Gaussian number added to every voxel, columns first.
    fn noise(&mut self, mov: &mut Mri, sd: f64) -> Result<(), Stop> {
        let t = text()
            .words(format!("Adding noise, Seed = {}, ", self.o.seed))
            .numbers(b"stddev = %lf\n", &[sd]);
        self.both(&t);
        let g = &mov.geom;
        let (w, h, d) = (g.width, g.height, g.depth);
        for c in 0..w {
            for r in 0..h {
                for s in 0..d {
                    let v = self.p.mri_get_vox_val(mov, c, r, s, 0, 0)?;
                    let n = sd * self.p.pdf_gaussian() + 0.0;
                    let v = (f64::from(v) + n) as f32;
                    self.p.mri_set_vox_val(mov, c, r, s, 0, v, 0)?;
                }
            }
        }
        Ok(())
    }

    /// `--profile`: a hundred evaluations timed.
    fn profile(&mut self, r: &mut Ready) -> Result<i32, Stop> {
        let every = self.o.every;
        self.say(&format!(
            "Profiling over 100 iterations, nsubsamp = {every}\n"
        ));
        let (v, _) = chosen(&r.sides, every.max(1) as usize);
        r.ground.checked(self.p)?;
        let begun = std::time::Instant::now();
        for _ in 0..100 {
            let threads = self.threads;
            self.p.put_out(&r.ground.said());
            r.ground.mean_cost(self.p, &v, &r.ground.start, threads)?;
        }
        let time = begun.elapsed().as_secs_f64();
        let t = text()
            .numbers(b"ttot = %g\n", &[time])
            .numbers(b"tper = %g\n", &[time / 100.0]);
        self.p.put_out(&t.0);
        Ok(0)
    }

    /// §8's volumes of the first costs.
    fn first_costs(&mut self, r: &Ready) -> Result<(), Stop> {
        let Some(stem) = &self.o.first_cost_stem else {
            return Ok(());
        };
        r.ground.checked(self.p)?;
        self.p.put_out(&r.ground.said());
        let (v, places) = chosen(&r.sides, 1);
        let first = self.per_vertex(r, &v, &places, &r.ground.start)?.cost;
        for k in used(self.o) {
            save_values(self.p, stem, k, "init cost", &r.ground.volume, &first[k])?;
        }
        self.first_values = Some(first);
        Ok(())
    }

    /// Each vertex's cost and contrast at a registration, 0 where it does not count.
    fn per_vertex(
        &mut self,
        r: &Ready,
        v: &Vertices,
        places: &[(u8, u32)],
        at: &Matrix,
    ) -> Result<PerVertex, Stop> {
        let zeros = || [0, 1].map(|k: usize| vec![0f32; r.sides[k].vertices.len()]);
        let mut to = PerVertex {
            cost: zeros(),
            contrast: zeros(),
        };
        let mut at_place = places.iter();
        r.ground.measures(self.p, v, at, |own| {
            if let (Some(&(h, i)), Some(own)) = (at_place.next(), own) {
                to.cost[usize::from(h)][i as usize] = own.cost as f32;
                to.contrast[usize::from(h)][i as usize] = own.contrast as f32;
            }
        })?;
        Ok(to)
    }

    /// `--surf-cost`, `--surf-con`: the final values per vertex.
    fn last_values(&mut self, r: &Ready, v: &PerVertex) -> Result<(), Stop> {
        for k in used(self.o) {
            for (stem, what, v) in [
                (&self.o.cost_stem, "cost", &v.cost),
                (&self.o.contrast_stem, "con", &v.contrast),
            ] {
                if let Some(stem) = stem {
                    save_values(self.p, stem, k, what, &r.ground.volume, &v[k])?;
                }
            }
        }
        Ok(())
    }

    fn search(&mut self, r: &mut Ready) -> Result<i32, Stop> {
        let o = self.o;
        self.first_costs(r)?;
        if o.first_cost_only && o.first_cost_stem.is_some() {
            self.say("Init surf cost only requested, so exiting now\nmri_segreg done\n");
            return Ok(0);
        }
        let every = o.every.max(1) as usize;
        let (vertices, places) = chosen(&r.sides, every);
        let mut s = Search::new(&r.ground, vertices, self.threads);
        let start = r.ground.start.clone();
        let relative = s.relative(self.p, &start)?;
        if let Some(name) = &o.relative_file {
            let t = text().numbers(b"%lf\n", &[relative]);
            save(self.p, &Some(name.clone()), t)?;
            return Ok(0);
        }
        let first = s.measures(self.p, &start)?;
        self.p.put_out(&r.ground.said());
        if first.count == 0 {
            self.p.note(&FS_2051, "no vertex has a value in the volume");
            if self.p.mode().fix() {
                self.p
                    .put_err(b"ERROR: no vertex of the surfaces has a value in the volume\n");
                return Err(Stop::Exit(1));
            }
        }
        self.p
            .put_out(&costs("Initial costs", "", &first, relative).0);
        self.sum
            .write(&costs("Initial costs", "0", &first, relative).0);
        self.sum.flush();
        let line = |m: &Measures| {
            text()
                .numbers(b"%lf ", &[m.cost, m.white[0], m.cortex[0], m.contrast[0]])
                .words(b"\n")
        };
        save(self.p, &o.first_file, line(&first))?;
        self.warned(&first, "is", "expecting");
        let mut at = START;
        if o.one {
            s.one(self.p, &mut self.sum, o, &mut at)?;
            if o.search_only {
                return Ok(self.stopped());
            }
        }
        if o.grid {
            s.grid(self.p, &mut self.sum, o, &r.sides, &mut at)?;
            if o.search_only {
                return Ok(self.stopped());
            }
            let vertices = s.vertices;
            self.interpolation_after(&mut r.ground);
            s = Search::new(&r.ground, vertices, self.threads);
        }
        let found = s.powell(self.p, o, &r.volume_name, &mut at)?;
        let best = r.ground.registration(self.p, &at)?;
        let last_relative = s.relative(self.p, &best)?;
        self.p.put_out(&r.ground.said());
        let last = s.measures(self.p, &best)?;
        let wants = o.cost_stem.is_some() || o.contrast_stem.is_some();
        let mut values = if wants || o.difference_stem.is_some() {
            Some(self.per_vertex(r, &s.vertices, &places, &best)?)
        } else {
            None
        };
        if let Some(v) = &mut values {
            self.left_over(&mut v.cost);
        }
        if let Some(v) = &values {
            self.last_values(r, v)?;
        }
        self.difference(r, values.as_ref().map(|v| &v.cost))?;
        self.told(&found, &at, &last);
        self.p.put_out(&r.ground.said());
        if let Some(v) = &values {
            self.last_values(r, v)?;
        }
        save(self.p, &o.lowest_file, line(&last))?;
        if o.parameters_file.is_some() {
            let t = text()
                .numbers(b"%lf ", &at[..6])
                .words(b" ")
                .numbers(b"%lf ", &at[6..])
                .words(b"\n");
            save(self.p, &o.parameters_file, t)?;
        }
        self.result(
            r,
            &first,
            &last,
            relative,
            last_relative,
            &found,
            &at,
            &best,
        )?;
        self.p.put_out(b"mri_segreg done\n");
        Ok(0)
    }

    fn stopped(&mut self) -> i32 {
        self.say("PreOptOnly specified, so exiting now\n");
        0
    }

    /// `--surf-cost-diff`: the last costs less the first ones.
    fn difference(&mut self, r: &Ready, costs: Option<&[Vec<f32>; 2]>) -> Result<(), Stop> {
        let (Some(stem), Some(costs)) = (&self.o.difference_stem, costs) else {
            return Ok(());
        };
        let Some(first) = self.first_values.take() else {
            if self.p.mode().reproduce() {
                self.p.note(&FS_1933, "FreeSurfer's crash");
                return Err(CRASHED);
            }
            self.p.note(&FS_1933, "an error");
            self.p
                .put_err(b"ERROR: --surf-cost-diff needs --init-surf-cost\n");
            return Err(Stop::Exit(1));
        };
        let mut zeros = false;
        if self.o.cost_stem.is_none() {
            self.p.note(&FS_1933, "the difference without --surf-cost");
            zeros = self.p.mode().reproduce();
        }
        for k in used(self.o) {
            let one = |(a, b): (&f32, &f32)| if zeros { 0.0 } else { a - b };
            let d: Vec<f32> = costs[k].iter().zip(&first[k]).map(one).collect();
            save_values(self.p, stem, k, "diff", &r.ground.volume, &d)?;
        }
        self.first_values = Some(first);
        Ok(())
    }

    /// FS-1934: with a subsampling FreeSurfer leaves the first costs at the vertices it does not evaluate at the end.
    fn left_over(&mut self, costs: &mut [Vec<f32>; 2]) {
        let Some(first) = self.first_values.as_ref().filter(|_| self.o.every > 1) else {
            return;
        };
        if self.p.mode().reproduce() {
            let evaluated = std::mem::replace(costs, first.clone());
            for (to, from) in costs.iter_mut().zip(&evaluated) {
                for v in (0..to.len()).step_by(self.o.every as usize) {
                    to[v] = from[v];
                }
            }
        }
        self.p
            .note(&FS_1934, "the vertices left out by the subsampling");
    }

    /// FS-1931: after the grid search FreeSurfer interpolates between the voxels, whatever was asked.
    fn interpolation_after(&mut self, g: &mut Ground) {
        if self.o.interp == options::TRILINEAR {
            return;
        }
        let name = options::lossy(&self.o.interp_name).into_owned();
        self.p
            .note(&FS_1931, format!("the interpolation asked for, {name}"));
        if self.p.mode().reproduce() {
            (g.slow, g.reading) = (None, Reading::Linear);
        }
    }

    /// The warning of a contrast of the other sign than expected.
    fn warned(&mut self, m: &Measures, is: &str, expected: &str) {
        let sign = self.o.form.shown();
        let d = m.contrast[0];
        let (found, wanted, option, looks) = if sign < 0 && d < 0.0 {
            ("negative", "positive", "--T1", "T1")
        } else if sign > 0 && d > 0.0 {
            ("positive", "negative", "--T2", "T2")
        } else {
            return;
        };
        let t = format!(
            "\n\nWARNING: initial G-W contrast {is} {found}, but {expected} {wanted}.\n\
             If the mov data has a {looks} contrast, re-run with {option}\n\n\n"
        );
        self.both(&text().words(t));
    }

    /// The optimum's lines on standard output.
    fn told(&mut self, f: &search::Found, at: &Parameters, last: &Measures) {
        let mut t = text()
            .words(format!("Number of iterations {:5}\n", f.iterations))
            .numbers(b"Min cost was %lf\n", &[last.cost])
            .words(format!("Number of FunctionCalls {:5}\n", f.evaluations))
            .numbers(b"TolPowell %lf\n", &[self.o.tolerance])
            .words(format!("nMaxItersPowell {}\n", self.o.most))
            .numbers(b"OptimizationTime %lf sec\n", &[f.seconds])
            .words(b"Parameters at optimum (transmm) ")
            .numbers(b"%8.5lf ", &at[..2])
            .numbers(b"%8.5lf\n", &at[2..3])
            .words(b"Parameters at optimum (rotdeg) ")
            .numbers(b"%8.5lf ", &at[3..6])
            .words(b"\n");
        if self.o.parameters > 6 {
            t = t
                .words(b"Parameters at optimum (scale) ")
                .numbers(b"%8.5lf ", &at[6..8])
                .numbers(b"%8.5lf\n", &at[8..9]);
        }
        if self.o.parameters > 9 {
            t = t
                .words(b"Parameters at optimum (shear) ")
                .numbers(b"%8.5lf ", &at[9..11])
                .numbers(b"%8.5lf\n", &at[11..12]);
        }
        self.p.put_out(&t.0);
    }

    /// §7: the result's lines and files.
    #[allow(clippy::too_many_arguments)]
    fn result(
        &mut self,
        r: &Ready,
        first: &Measures,
        last: &Measures,
        relative: f64,
        last_relative: f64,
        f: &search::Found,
        at: &Parameters,
        best: &Matrix,
    ) -> Result<(), Stop> {
        let o = self.o;
        self.p.put_out(&costs("Final costs", "", last, relative).0);
        self.sum.write(&costs("Final costs", "0", last, relative).0);
        self.sum.flush();
        let mut t = text()
            .words(format!("Number of iterations {:5}\n", f.iterations))
            .numbers(b"Min cost was %lf\n", &[last.cost])
            .numbers(b"RelMinCost %8.4lf\n", &[last_relative])
            .words(format!("Number of FunctionCalls {:5}\n", f.evaluations))
            .numbers(b"OptimizationTime %lf sec\n", &[f.seconds])
            .words(b"Parameters at optimum (transmm, rotdeg)\n")
            .numbers(b"%8.5lf ", &at[..6])
            .words(b"\n");
        if o.parameters > 6 {
            t = t
                .words(b"Parameters at optimum (scale)  ")
                .numbers(b"%8.5lf ", &at[6..8])
                .numbers(b"%8.5lf\n", &at[8..9]);
        }
        if o.parameters > 9 {
            t = t
                .words(b"Parameters at optimum (shear)  ")
                .numbers(b"%8.5lf ", &at[9..11])
                .numbers(b"%8.5lf\n", &at[11..12]);
        }
        let deviation = |t: Text, name: &str, v: [f64; 2]| {
            t.words(name)
                .numbers(b"%10.4lf +/- ", &v[..1])
                .numbers(b"%8.4lf\n", &v[1..])
        };
        t = t.words(format!("Number of surface hits {}\n", last.count));
        t = deviation(t, "WM  Intensity ", last.white);
        t = deviation(t, "Ctx Intensity ", last.cortex);
        t = deviation(t, "Pct Contrast  ", last.contrast);
        t = t
            .numbers(b"Cost at optimum %8.4lf\n", &[last.cost])
            .numbers(b"RelCostOptimum %8.4lf\n", &[last_relative]);
        t = t
            .words(format!("nhits={:7} ", last.count))
            .numbers(b"wmmn=%10.4lf ", &[last.white[0]])
            .numbers(b"wmstd=%8.4lf ", &[last.white[1]])
            .numbers(b"constd=%10.4lf ", &[last.contrast[1]])
            .numbers(b"ctxmn=%10.4lf ", &[last.cortex[0]])
            .numbers(b"ctxstd=%8.4lf ", &[last.cortex[1]])
            .numbers(b"conmn = %8.4lf ", &[last.contrast[0]])
            .numbers(b"costmn = %8.4lf ", &[last.cost])
            .words(b"\n#C# ");
        t = t
            .numbers(b"%7.3lf ", &at[..3])
            .numbers(b"%6.3lf ", &at[3..6])
            .numbers(b"%lf %lf ", &[])
            .numbers(b"%lf ", &[0.0, 0.0])
            .numbers(
                b"%lf ",
                &[last.cost, last.white[0], last.cortex[0], last.contrast[0]],
            )
            .numbers(b"%lf ", &[o.centre, o.slope])
            .words(format!("{:5} {}\n", o.every, i32::from(o.mask)));
        t = t.words(b"Reg at min cost was \n").matrix(best).words(b"\n");
        self.sum.write(&t.0);
        let t = text().words(b"Reg at min cost was \n").matrix(best);
        self.p.put_out(&t.words(b"\n").0);
        self.registration(r, best)?;
        if let Some(name) = &o.out {
            self.resampled(r, best, name)?;
        }
        let given = text().words(b"Original Reg \n").matrix(&r.given);
        self.p.put_out(&given.words(b"\n").0);
        let mut d = r.given.clone();
        for i in 1..=4 {
            for j in 1..=4 {
                d.set(i, j, r.given.at(i, j) - best.at(i, j));
            }
        }
        let t = text().words(b"Original Reg - Optimal Reg\n").matrix(&d);
        self.both(&t.words(b"\n"));
        self.p.flush();
        self.displaced(r, &d, last, f, at)?;
        self.warned(first, "was", "expected");
        Ok(())
    }

    /// The registration written.
    fn registration(&mut self, r: &Ready, best: &Matrix) -> Result<(), Stop> {
        let name = self.o.out_reg.clone().unwrap_or_default();
        let kind = self.p.transform_file_name_type(&name);
        let line = format!(", type = {kind} \n");
        self.p
            .put_out(&[b"Writing optimal reg to ", &name[..], line.as_bytes()].concat());
        if kind != lta_type::TRANSFORM_ARRAY_TYPE {
            if self.written(r, best, &name) != 0 {
                unwritten(self.p, &name)?;
            }
            return Ok(());
        }
        self.say("saving transform to LTA file\n");
        let mut lta = self.p.lta_alloc(1, None)?;
        lta.kind = lta_type::REGISTER_DAT;
        lta.subject = self.o.subject.clone().unwrap_or_default();
        lta.fscale = self.o.start.as_ref().map_or(1.0, |s| s.intensity);
        let t = &mut lta.xforms[0];
        t.sigma = 10000.0;
        t.m_l = Some(best.clone());
        t.src = r.target.geom.clone();
        t.src.fname = r.target_name.clone();
        t.dst = r.ground.volume.geom.clone();
        t.dst.fname = r.volume_name.clone();
        (t.src.valid, t.dst.valid) = (1, 1);
        self.p.note(&FS_2024, "the two volumes of the transform");
        if self.p.mode().fix() {
            std::mem::swap(&mut t.src, &mut t.dst);
        }
        if self.p.lta_write(&lta, &name)? != 0 {
            unwritten(self.p, &name)?;
        }
        Ok(())
    }

    /// A `register.dat`.
    fn written(&mut self, r: &Ready, m: &Matrix, name: &[u8]) -> i32 {
        write_register(self.p, self.o, &r.ground.volume, m, name)
    }

    /// `--o`: the volume in the anatomical one's space.
    fn resampled(&mut self, r: &Ready, best: &Matrix, name: &[u8]) -> Result<(), Stop> {
        self.p
            .put_out(&[b"Writing output volume to ", name, b" \n"].concat());
        let v = &r.ground.volume;
        let m = self
            .p
            .vox2vox_from_tkreg(&v.geom, &r.target.geom, Some(best))?;
        let mut out = self.p.mri_clone_by_space(&r.target, 3, 1)?;
        let linear = options::TRILINEAR;
        let (vsm, then, axis) = (r.map.as_ref(), self.o.vsm_reg.as_ref(), self.o.vsm_axis);
        self.p
            .mri_vol2vol_vsm(v, &mut out, m.as_ref(), linear, 0.0, vsm, then, axis)?;
        if self.p.mri_write(&mut out, name, 0)? != 0 {
            unwritten(self.p, name)?;
        }
        Ok(())
    }

    /// The displacement of the white matter's points.
    fn displaced(
        &mut self,
        r: &Ready,
        d: &Matrix,
        last: &Measures,
        f: &search::Found,
        at: &Parameters,
    ) -> Result<(), Stop> {
        let mut sums = [0.0f64; 2];
        let (mut most, mut n) = (0.0f64, 0usize);
        for (k, side) in r.sides.iter().enumerate() {
            if !self.o.sides[k] {
                continue;
            }
            self.say(&format!("Computing change in {} position\n", NAMES[k]));
            for v in &side.vertices {
                let [x, y, z] = v.white;
                let row = |i: i32| d.at(i, 1) * x + d.at(i, 2) * y + d.at(i, 3) * z + d.at(i, 4);
                let [a, b, c] = [row(1), row(2), row(3)];
                let far = f64::from((a * a + b * b + c * c).sqrt());
                sums[0] += far;
                sums[1] += far * far;
                most = most.max(far);
                n += 1;
            }
            if k == 0 {
                let t = text().numbers(b"LH rmsDiffMean %lf\n", &[sums[0] / n as f64]);
                self.p.put_out(&t.0);
            }
        }
        let mean = sums[0] / n as f64;
        let mut sd = larmorx_fs_core::numbers::sum2stddev(sums[0], sums[1], n as i32);
        if !self.o.sides[1] {
            self.p.note(
                &FS_1932,
                "the displacement's standard deviation with --lh-only",
            );
            if self.p.mode().reproduce() {
                sd = 0.0;
            }
        }
        let t = text()
            .words(b"Surface-RMS-Diff-mm ")
            .numbers(b"%lf ", &[mean, sd])
            .numbers(b"%lf\n", &[most]);
        self.both(&t);
        if let Some(name) = &self.o.distance_file {
            let t = text()
                .numbers(b"%12.9lf ", &[mean, sd, most])
                .words(b"  ")
                .numbers(b"%12.9lf  ", &[last.cost])
                .words(format!("{:3}  ", f.evaluations))
                .numbers(b"%7.3lf ", &at[..3])
                .numbers(b"%6.3lf ", &at[3..6])
                .numbers(b" %lf", &[last.white[0], last.cortex[0], last.contrast[0]])
                .words(b" \n");
            save(self.p, &Some(name.clone()), t)?;
        }
        Ok(())
    }
}

/// A `register.dat` of a registration of `volume`.
fn write_register(p: &mut Process, o: &Options, volume: &Mri, m: &Matrix, name: &[u8]) -> i32 {
    let info = RegisterInfo {
        subject: o.subject.as_deref(),
        inplane: volume.geom.xsize,
        betplane: volume.geom.zsize,
        intensity: o.start.as_ref().map_or(1.0, |s| s.intensity),
        method: 0,
    };
    p.regio_write_register(name, &info, m)
}

/// The lines of an evaluation.
fn costs(title: &str, mark: &str, m: &Measures, relative: f64) -> Text {
    let mut t = text().words(format!(
        "{title} ----------------\nNumber of surface hits {}\n",
        m.count
    ));
    for (name, v) in [
        ("WM  Intensity", m.white),
        ("Ctx Intensity", m.cortex),
        ("Pct Contrast", m.contrast),
    ] {
        let blank = if name.starts_with('P') { "  " } else { " " };
        t = t
            .words(format!("{name}{mark}{blank}"))
            .numbers(b"%10.4lf +/- ", &v[..1])
            .numbers(b"%8.4lf\n", &v[1..]);
    }
    t.numbers(b"Cost %8.4lf\n", &[m.cost])
        .numbers(b"RelCost %8.4lf\n", &[relative])
}

/// `--abs`: every voxel's absolute value.
fn absolute(p: &mut Process, m: &mut Mri) -> Result<(), Stop> {
    let g = &m.geom;
    let (w, h, d) = (g.width, g.height, g.depth);
    for f in 0..m.nframes {
        for s in 0..d {
            for r in 0..h {
                for c in 0..w {
                    let v = p.mri_get_vox_val(m, c, r, s, f, 0)?;
                    p.mri_set_vox_val(m, c, r, s, f, v.abs(), 0)?;
                }
            }
        }
    }
    Ok(())
}
