// SPDX-License-Identifier: Apache-2.0
//! The registration by several fields at once (`-addframe`, `-overlay`, `-distance`; `specs/mris_register.md` §3b): the sulcal depth, the
//! intensities half way through the cortex, distances from structures, any numbers a vertex has.

use std::time::Instant;

use larmorx_core::defects::{
    FS_1763, FS_1764, FS_1765, FS_1766, FS_1767, FS_1768, FS_2337, FS_2338,
};
use larmorx_fs_core::process::{BUILD_ROOT, codes};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::map::{Blur, Map, Target, sample, warn_off_centre};
use larmorx_fs_surf::names::folder;
use larmorx_fs_surf::shape::{Shape, fours};
use larmorx_fs_surf::surface::Values;
use larmorx_fs_surf::{Surface, positions, values};

use super::held;
use super::literal::{Registration, norm};
use super::options::Options;
use super::{told, turn};
use crate::mris_inflate::inflation::{Fitting, Part, Uneven, still};
use crate::mris_inflate::text;
use crate::mris_sphere::literal::Unfolding;

/// The fields a number names; the two without a name are worked out of a surface.
pub(super) const NAMES: [Option<&str>; 16] = [
    None,
    Some("sulc"),
    None,
    Some("graymid"),
    Some("T1mid"),
    Some("T2mid"),
    Some("PDmid"),
    Some("amygdala_dist"),
    Some("hippocampus_dist"),
    Some("pallidum_dist"),
    Some("putamen_dist"),
    Some("caudate_dist"),
    Some("latventricle_dist"),
    Some("inflatventricle_dist"),
    Some("overlay"),
    Some("distance_transform"),
];
/// The most fields there may be.
const MOST: usize = 50;

/// One field: its number, its place in the average brain's map, its weights.
#[derive(Clone, Debug)]
pub(crate) struct Field {
    pub number: usize,
    pub place: i32,
    pub weight: f32,
    pub polar: f32,
    /// The file of an overlay, and how often it is averaged.
    pub overlay: Option<(Vec<u8>, i32)>,
}

impl Field {
    fn is_distance(&self) -> bool {
        matches!(self.number, 7..=13 | 15)
    }

    fn counts(&self) -> bool {
        (self.weight + self.polar).abs() >= f32::EPSILON
    }
}

/// One more field, or the program's end.
pub(super) fn add(p: &mut Process, o: &mut Options, f: Field) -> Result<(), Stop> {
    if o.fields.len() >= MOST {
        p.note(&FS_1768, "an error (FreeSurfer writes past its table)");
        let t = format!("mris_register: too many fields ({MOST} at most)");
        p.error_exit(codes::BAD_PARM, t.as_bytes())?;
        return Err(Stop::Exit(1));
    }
    o.fields.push(f);
    Ok(())
}

/// `<folder>/../<other>/<hemi>.<name>` of a surface.
fn beside(folder: &[u8], other: Option<&[u8]>, side: &[u8], name: &[u8]) -> Vec<u8> {
    let other = other.unwrap_or(b"label");
    [folder, b"/../", other, b"/", side, name].concat()
}

/// The map has three frames for every overlay; false after a message.
pub(super) fn fits(p: &mut Process, o: &Options, atlas: &Map) -> Result<bool, Stop> {
    let n = o.fields.iter().filter(|f| f.overlay.is_some()).count();
    if n == 0 || atlas.frames.len() == 3 * n {
        return Ok(true);
    }
    let t = format!(
        "template frames ({}) doesn't match input ({} x {n}) = {}\n",
        atlas.frames.len(),
        3,
        3 * n
    );
    p.error_exit(codes::BAD_PARM, t.as_bytes())?;
    Ok(false)
}

/// The overlays of another subject's sphere as a map (`-1`), or the exit status after a message.
pub(super) fn map_of(
    p: &mut Process,
    surface: &Surface,
    s: &mut Shape,
    o: &Options,
    folder: &[u8],
    side: &[u8],
    cols: usize,
) -> Result<Result<Vec<Vec<f32>>, i32>, Stop> {
    let mut frames = Vec::new();
    for f in &o.fields {
        let Some((name, _)) = &f.overlay else {
            continue;
        };
        let file = beside(folder, o.overlays.as_deref(), side, name);
        let Ok(mut own) = values::read_array(p, surface, &file)? else {
            let t = [b"mris_register: could not read overlay from ", &file[..]].concat();
            p.error_exit(codes::NO_FILE, &t)?;
            return Ok(Err(1));
        };
        norm(p, s, o, &mut own);
        p.put_err(
            &[
                b"computing parameterization for overlay ",
                &file[..],
                b"...\n",
            ]
            .concat(),
        );
        frames.push(Map::of_surface(p, s, &own, cols, 2 * cols));
        frames.push(vec![1.0; 2 * cols * cols]);
        frames.push(vec![0.0; 2 * cols * cols]);
    }
    Ok(Ok(frames))
}

/// A distance divided by the largest of all, when there is one above 0.
fn by_the_largest(p: &mut Process, s: &Shape, v: &mut [f32]) {
    let there = || (0..v.len()).filter(|&i| !s.is_ripped(i));
    let most = there().fold(0f32, |m, i| if v[i] > m { v[i] } else { m });
    if most <= 0.0 {
        return;
    }
    let t = text("%2.1f", most.into());
    p.put_out(format!("normalizing max {t} to be in [0 1]\n").as_bytes());
    for (i, x) in v.iter_mut().enumerate() {
        if !s.is_ripped(i) {
            *x /= most;
        }
    }
}

fn normalized(p: &mut Process, s: &Shape, o: &Options, f: &Field, v: &mut [f32]) {
    if f.is_distance() {
        by_the_largest(p, s, v);
    } else {
        norm(p, s, o, v);
    }
}

/// Whether a sphere's box is further from the origin than FreeSurfer bears.
fn off_centre(s: &mut Shape) -> bool {
    s.measure_bounds();
    let c = s.bounds.centre;
    f64::from((c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt()) > 0.1
}

impl Registration<'_> {
    /// The registration by the fields there are; false after a message.
    pub(super) fn by_fields(&mut self, p: &mut Process) -> Result<bool, Stop> {
        let times = if self.o.again { 2 } else { 1 };
        for time in 0..times {
            let one = times == 2 && time == 0;
            if !self.fields_once(p, one, time > 0 || self.o.stay)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// `one`: the fit of a single field counts as well (the first of two registrations).
    fn fields_once(&mut self, p: &mut Process, one: bool, stay: bool) -> Result<bool, Stop> {
        let o = self.o.clone();
        let began = Instant::now();
        let mut s = self.shape.take().expect("the surface");
        if p.mode().reproduce() {
            p.note(&FS_1763, "every original distance 0, as in FreeSurfer");
            s.set_original();
        } else {
            p.note(
                &FS_1763,
                "the distances of the original surface (FreeSurfer takes the sphere for it: every one is 0)",
            );
            s.set_hops(p, 3)?;
            let mean = s.mean_neighbours;
            s.reset_hops(p, 1)?;
            self.reach(p, &mut s)?;
            if !p.env.is_set("MRIS_REGISTER_NEW_BEHAVIOR") {
                s.mean_neighbours = mean;
            }
        }
        let numbered = o.fields.iter().enumerate().filter(|(_, f)| f.counts());
        let (given, mut fields): (Vec<usize>, Vec<Field>) =
            numbered.map(|(i, f)| (i, f.clone())).unzip();
        if fields.is_empty() {
            self.shape = Some(s);
            return Ok(true);
        }
        p.put_err(format!("MRISvectorRegister will use {} fields\n", fields.len()).as_bytes());
        let (steps, run) = self.ready(p, s);
        let mut u = Unfolding::new(run, &steps, self.surface.hemisphere);
        (u.flat, u.run.careful, u.run.done) = (o.flat, o.careful, self.done);
        u.run.told = self.energies;
        u.run.labels = o.labels.clone();
        if !u.told(p) {
            (u.run.shape.angle, u.run.shape.original_angle) = (None, None);
        }
        u.run.weights.nonlinear_area = self.steps.weights.nonlinear_area;
        if !one {
            u.run.weights.correlation = 0.0;
        }
        let settings = self.settings_now(p, &u);
        self.open_log(p, &mut u, &settings)?;
        let mut own = Vec::new();
        for (i, f) in fields.iter_mut().enumerate() {
            let [w, q] = [f.weight, f.polar].map(|w| text("%2.1f", w.into()));
            p.put_err(
                format!("  -loading field {i} with correlation coefficients ( {w} , {q} )...\n")
                    .as_bytes(),
            );
            let Some(v) = self.numbers_of(p, &mut u, f)? else {
                return Ok(false);
            };
            own.push(v);
        }
        if fields.iter().any(|f| f.polar != 0.0) {
            p.note(
                &FS_1767,
                "one vector in the place of every vertex's pull, as in FreeSurfer",
            );
        }
        // (what the surface holds when the first width's files are written: the last numbers read)
        let read = fields.iter().rposition(Field::counts);
        let mut held = own[read.unwrap_or(own.len() - 1)].clone();
        let mut stay = stay;
        for (i, sigma) in self.o.widths.clone().into_iter().enumerate() {
            self.extra.sigma = sigma.into();
            self.tell_width(p, &mut u, sigma);
            let Some(mut parts) = self.parts(p, &mut u, &fields, &own, sigma)? else {
                return Ok(false);
            };
            for (q, &i) in parts.iter_mut().zip(&given) {
                q.given = i;
            }
            self.numbers = parts.first().map(|f| f.own.clone()).unwrap_or_default();
            if let Some(wall) = self.wall {
                p.put_out(held::SAID);
                wall.leave_out(&mut u.run.shape);
            }
            let n = parts[0].own.len();
            // (the average brain's first frames, as a field that has their place left them)
            let first = match (fields.iter().zip(&parts)).rfind(|(f, _)| f.place == 0) {
                Some((_, f)) => [f.target.mean.clone(), f.target.variance.clone()],
                None => [0, 1].map(|k| self.atlas.frames[k].clone()),
            };
            let [mean, variance] = first;
            u.run.fitting = Some(Fitting {
                target: Target {
                    radius: u.run.shape.radius as f32,
                    exact: false,
                    least: 0.0,
                    cols: self.atlas.cols,
                    rows: self.atlas.rows,
                    mean,
                    variance,
                },
                own: self.numbers.clone(),
                parts,
                from: self.from.clone(),
                uneven: self.o.uneven.then(|| Uneven::new(n)),
            });
            self.write_fields(p, &mut u, &held, sigma, i == 0)?;
            let parts = &u.run.fitting.as_ref().expect("the fields").parts;
            let weighs = |q: &&Part| q.weight + q.polar != 0.0;
            if let Some(q) = parts
                .iter()
                .find(weighs)
                .filter(|_| u.run.records.is_some())
            {
                held.clone_from(&q.own);
            }
            if !stay {
                stay = true;
                let range = [o.least_angle, o.largest_angle];
                self.before_turn(p, &mut u)?;
                u.run.done += turn::by_halves(p, &mut u, range, o.angles)?;
                if o.steps != 0
                    && let Some(r) = &mut u.run.records
                {
                    r.write_shape(p, &u.run.shape, b"rotated")?;
                }
                self.from = std::sync::Arc::new(u.run.shape.at.clone());
                u.run.fitting.as_mut().expect("the fields").from = self.from.clone();
            }
            u.run.moving = still(&u.run.shape);
            let from = u.run.averages;
            self.before_round(p, &mut u, from);
            u.sweep(p, from, false)?;
        }
        // (both stay for a second registration)
        u.run.tolerance /= 10.0;
        u.run.weights.nonlinear_area *= 5.0;
        (self.steps.tolerance, self.steps.weights.nonlinear_area) =
            (u.run.tolerance, u.run.weights.nonlinear_area);
        let from = u.run.averages;
        told::both(p, &mut u, "\nRemoving remaining folds...\n");
        u.sweep(p, from, false)?;
        self.after(p, &mut u, began);
        (self.done, self.energies) = (u.run.done, u.run.told);
        self.records = u.run.records.take();
        self.shape = Some(u.run.shape.restored());
        Ok(true)
    }

    /// A field's own numbers, normalized; none after a message that ends the program.
    fn numbers_of(
        &self,
        p: &mut Process,
        u: &mut Unfolding,
        f: &mut Field,
    ) -> Result<Option<Vec<f32>>, Stop> {
        let (o, side) = (&self.o, self.surface.hemisphere.prefix());
        let n = self.surface.mesh.vertices();
        let mut v = Values::none(n);
        let mut own = if let Some((name, averages)) = &f.overlay {
            let file = beside(
                folder(&self.surface.name),
                o.overlays.as_deref(),
                side,
                name,
            );
            p.put_out(&[b"reading overlay file ", &file[..], b"...\n"].concat());
            let Ok(mut v) = values::read_array(p, self.surface, &file)? else {
                let t = [b"mris_register: could not read overlay file ", &file[..]].concat();
                p.error_exit(codes::BAD_PARM, &t)?;
                return Ok(None);
            };
            if let Some(wall) = self.wall {
                p.put_out(held::SAID);
                wall.leave_out(&mut u.run.shape);
            }
            if *averages > 0 {
                if p.mode().reproduce() {
                    p.note(&FS_1765, "no averages, as in FreeSurfer");
                } else {
                    p.note(&FS_1765, "the averages asked for (FreeSurfer makes none)");
                    u.run.shape.average_numbers(&mut v, *averages);
                }
            }
            v
        } else if let Some(name) = NAMES[f.number] {
            let file = [side, name.as_bytes()].concat();
            if values::read_values(p, self.surface, &file, &mut v)? != 0 {
                let t = [
                    b"MRISvectorRegister: could not read curvature file '",
                    &file[..],
                    b"'\nsetting up correlation coefficient to zero\n",
                ]
                .concat();
                p.put_err(&t);
                (f.weight, f.polar) = (0.0, 0.0);
                return Ok(Some(vec![0.0; n]));
            }
            v.curvature
        } else {
            let name = if f.number == 0 {
                &b"inflated"[..]
            } else {
                &o.original
            };
            return self.bent(p, u, name);
        };
        normalized(p, &u.run.shape, o, f, &mut own);
        Ok(Some(own))
    }

    /// The mean curvature of another surface of the same folder.
    fn bent(
        &self,
        p: &mut Process,
        u: &mut Unfolding,
        name: &[u8],
    ) -> Result<Option<Vec<f32>>, Stop> {
        if p.mode().reproduce() {
            p.note(&FS_1766, "FreeSurfer's failed assertion");
            let file = format!("{BUILD_ROOT}/utils/mrisurf_metricProperties.cpp");
            return Err(p.assert_failed(file.as_bytes(), 4276, b"1 <= nsize && nsize < 4"));
        }
        p.note(
            &FS_1766,
            "the curvature worked out (FreeSurfer ends with a failed assertion)",
        );
        let mut other = self.surface.clone();
        if positions::read_vertex_positions(p, &mut other, name)? != 0 {
            let t = [b"mris_register: could not read surface file ", name].concat();
            p.error_exit(codes::NO_FILE, &t)?;
            return Ok(None);
        }
        let at = fours(&other.position);
        let v = u.elsewhere(p, &at, |p, s| {
            let mut v = s.curvatures(p)?.map(|c| c.mean).unwrap_or_default();
            norm(p, s, &self.o, &mut v);
            Ok(v)
        })?;
        Ok(Some(v))
    }

    /// Every field's two maps of one width: the average brain's as this surface samples them, and the surface's own numbers.
    fn parts(
        &self,
        p: &mut Process,
        u: &mut Unfolding,
        fields: &[Field],
        own: &[Vec<f32>],
        sigma: f32,
    ) -> Result<Option<Vec<Part>>, Stop> {
        let s = &mut u.run.shape;
        let threads = s.threads;
        let atlas = &self.atlas;
        let (cols, rows) = (atlas.cols, atlas.rows);
        let map = |frame: Vec<f32>, cols: usize| Map {
            cols,
            rows: frame.len() / cols,
            frames: vec![frame],
        };
        // (an average brain of one subject has no variances to blur)
        let both = atlas.frames.get(2).is_some_and(|f| f[0] > 1.0);
        // (what FreeSurfer says whether it blurs the variances or not)
        let t = format!(
            "blurring {} target fields (means and variances)...\n",
            fields.len()
        );
        p.put_err(t.as_bytes());
        let place = |f: &Field| usize::try_from(3 * i64::from(f.place)).unwrap_or(usize::MAX);
        if let Some(f) = (fields.iter()).find(|f| place(f).saturating_add(2) >= atlas.frames.len())
        {
            if p.mode().reproduce() {
                p.note(&FS_2337, "FreeSurfer's crash");
                return Err(Stop::Exit(139));
            }
            p.note(&FS_2337, "an error (FreeSurfer crashes)");
            let t = format!(
                "mris_register: the atlas has no place {} ({} frames, three a place)",
                f.place,
                atlas.frames.len()
            );
            p.error_exit(codes::BAD_PARM, t.as_bytes())?;
            return Ok(None);
        }
        // (each blur makes its own weights)
        let blurred = |p: &mut Process, f: &[f32], cols: usize| {
            Blur::default().blur(p, f, cols, sigma, threads)
        };
        let mut wanted = Vec::new();
        for f in fields {
            let mean = blurred(p, &atlas.frames[place(f)], cols);
            let variance = &atlas.frames[place(f) + 1];
            let variance = if both {
                blurred(p, variance, cols)
            } else {
                variance.clone()
            };
            wanted.push((mean, variance));
        }
        let at = |i: usize, f: &Field| {
            format!(
                "field {i} (frame = {}({}) - field = {})...\n",
                f.place,
                place(f),
                f.number
            )
        };
        if off_centre(s) {
            if p.mode().reproduce() {
                warn_off_centre(p, s);
                p.note(&FS_1764, "FreeSurfer's crash");
                return Err(Stop::Exit(139));
            }
            p.note(
                &FS_1764,
                "sampled on the sphere moved to the origin (FreeSurfer crashes)",
            );
        }
        let shared = |i: usize| (0..i).rev().find(|&k| fields[k].place == fields[i].place);
        let mixed = p.mode().reproduce();
        if (0..fields.len()).any(|i| shared(i).is_some()) {
            p.note(
                &FS_2338,
                if mixed {
                    "the numbers of fields at one place added up, as in FreeSurfer"
                } else {
                    "each field its own numbers (FreeSurfer adds up those of fields at one place)"
                },
            );
        }
        let mut parts: Vec<Part> = Vec::new();
        let mut held = Vec::new();
        for (i, (f, (mean, variance))) in fields.iter().zip(wanted).enumerate() {
            let mut v = sample(p, s, &map(mean, cols), 0);
            p.put_err(format!("normalized target {}", at(i, f)).as_bytes());
            normalized(p, s, &self.o, f, &mut v);
            let before = shared(i).filter(|_| mixed);
            let before = before.map(|k| parts[k].target.mean.clone());
            let before = before.unwrap_or_else(|| vec![0.0; cols * rows]);
            parts.push(Part {
                target: Target {
                    radius: s.radius as f32,
                    exact: true,
                    least: if f.is_distance() { 0.01 } else { 0.0 },
                    cols,
                    rows,
                    mean: Map::of_surface_onto(p, s, &v, cols, before),
                    variance,
                },
                own: Vec::new(),
                weight: f.weight,
                polar: f.polar,
                given: i,
            });
            held.push(v);
        }
        // (a ripped vertex holds the last number it had: its field's target's)
        let mut mine: Vec<Vec<f32>> = Vec::new();
        for (i, (v, held)) in own.iter().zip(&held).enumerate() {
            let there = (0..v.len()).map(|i| if s.is_ripped(i) { held[i] } else { v[i] });
            let there: Vec<f32> = there.collect();
            let before = shared(i).filter(|_| mixed).map(|k| mine[k].clone());
            let before = before.unwrap_or_else(|| vec![0.0; cols * rows]);
            mine.push(Map::of_surface_onto(p, s, &there, cols, before));
        }
        if mixed {
            // (one frame for all of a place's fields: the last of them has it whole)
            for i in (0..fields.len()).rev() {
                if let Some(k) = shared(i) {
                    mine[k] = mine[i].clone();
                    parts[k].target.mean = parts[i].target.mean.clone();
                }
            }
        }
        p.put_err(format!("blurring {} source field (means only)...\n", fields.len()).as_bytes());
        let mine: Vec<Vec<f32>> = (mine.iter()).map(|f| blurred(p, f, cols)).collect();
        for (i, (f, m)) in fields.iter().zip(mine).enumerate() {
            let mut v = sample(p, s, &map(m, cols), 0);
            p.put_err(format!("normalized source {}", at(i, f)).as_bytes());
            normalized(p, s, &self.o, f, &mut v);
            parts[i].own = v;
        }
        Ok(Some(parts))
    }
}
