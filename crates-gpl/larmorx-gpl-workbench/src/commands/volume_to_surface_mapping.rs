// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! `-volume-to-surface-mapping` (`AlgorithmVolumeToSurfaceMapping`).

use larmorx_core::cfmt::ostream;
use larmorx_core::defects::{WB_19, WB_23, WB_24, WB_40};
use larmorx_core::math::Libm;
use larmorx_core::parallel::{resolve_threads, with_threads};
use rayon::prelude::*;

use super::create_signed_distance_volume::distances_from;
use super::{Call, Command, Data};
use crate::dilation::{Bad, Method as DilationMethod, Request, dilated};
use crate::fileinfo::check_writable;
use crate::files::metric::MetricFile;
use crate::files::output;
use crate::files::palette::Palette;
use crate::files::source::{Interpolation, Sampler, SourceVolume};
use crate::files::surface::SurfaceFile;
use crate::files::volume::VolumeFile;
use crate::log::Events;
use crate::maths::{Number, Vec3, X86, cross, dot, length, normalize, sub, vertex_normals};
use crate::params::{Kind, Level, Parsed};
use crate::quick::{Needs, Quick, QuickScratch, other_mode};
use crate::ribbon::{ByVertex, Point, Ribbon, voxels_between};
use crate::space::VolumeSpace;
use crate::topology::same_mesh;
use crate::{Env, Error};

pub(super) const COMMAND: Command = Command {
    switch: "-volume-to-surface-mapping",
    short: "MAP VOLUME TO SURFACE",
    level,
    prose: include_str!("../text/volume-to-surface-mapping.txt"),
    run,
};

const RIBBON: &str = "-ribbon-constrained";
const MYELIN: &str = "-myelin-style";
/// How many vertices a thread takes at a time.
const AT_A_TIME: usize = 1024;

fn level() -> Level {
    let one =
        |kind: Kind, name: &'static str, text: &'static str| Level::new().input(kind, name, text);
    let ribbon = Level::new()
        .input(
            Kind::Surface,
            "inner-surf",
            "the inner surface of the ribbon",
        )
        .input(
            Kind::Surface,
            "outer-surf",
            "the outer surface of the ribbon",
        )
        .option(
            "-volume-roi",
            "use a volume roi",
            one(Kind::Volume, "roi-volume", "the roi volume file").option(
                "-weighted",
                "treat the roi values as weightings rather than binary",
                Level::new(),
            ),
        )
        .option(
            "-dilate-missing",
            "use dilation for small vertices that 'missed' the geometry tests",
            one(
                Kind::Double,
                "dist",
                "distance in mm for dilation (can be small, like 1mm)",
            )
            .option(
                "-nearest",
                "use nearest neighbor dilation (mainly useful for integer data)",
                Level::new(),
            ),
        )
        .option(
            "-voxel-subdiv",
            "voxel divisions while estimating voxel weights",
            one(
                Kind::Integer,
                "subdiv-num",
                "number of subdivisions, default 3",
            ),
        )
        .option(
            "-thin-columns",
            "use non-overlapping polyhedra",
            Level::new(),
        )
        .option(
            "-gaussian",
            "reduce weight to voxels that aren't near <surface>",
            one(
                Kind::Double,
                "scale",
                "value to multiply the local thickness by, to get the gaussian sigma",
            ),
        )
        .option(
            "-interpolate",
            "instead of a weighted average of voxels, interpolate at subpoints inside the ribbon",
            one(
                Kind::Text,
                "method",
                "interpolation method, must be CUBIC, ENCLOSING_VOXEL, or TRILINEAR",
            ),
        )
        .option(
            "-bad-vertices-out",
            "output an ROI of which vertices didn't intersect any valid voxels",
            Level::new().output(
                Kind::Metric,
                "roi-out",
                "the output metric file of vertices that have no data",
            ),
        )
        .option(
            "-output-weights",
            "write the voxel weights for a vertex to a volume file",
            one(
                Kind::Integer,
                "vertex",
                "the vertex number to get the voxel weights for, 0-based",
            )
            .output(
                Kind::Volume,
                "weights-out",
                "volume to write the weights to",
            ),
        )
        .option(
            "-output-weights-text",
            "write the voxel weights for all vertices to a text file",
            one(Kind::Text, "text-out", "output - the output text filename"),
        );
    let myelin = Level::new()
        .input(
            Kind::Volume,
            "ribbon-roi",
            "an roi volume of the cortical ribbon for this hemisphere",
        )
        .input(
            Kind::Metric,
            "thickness",
            "a metric file of cortical thickness",
        )
        .input(
            Kind::Double,
            "sigma",
            "gaussian kernel in mm for weighting voxels within range",
        )
        .option(
            "-legacy-bug",
            "emulate old v1.2.3 and earlier code that didn't follow a cylinder cutoff",
            Level::new(),
        );
    Level::new()
        .input(Kind::Volume, "volume", "the volume to map data from")
        .input(Kind::Surface, "surface", "the surface to map the data onto")
        .output(Kind::Metric, "metric-out", "the output metric file")
        .option(
            "-trilinear",
            "use trilinear volume interpolation",
            Level::new(),
        )
        .option(
            "-enclosing",
            "use value of the enclosing voxel",
            Level::new(),
        )
        .option("-cubic", "use cubic splines", Level::new())
        .option(RIBBON, "use ribbon constrained mapping algorithm", ribbon)
        .option(MYELIN, "use the method from myelin mapping", myelin)
        .option(
            "-subvol-select",
            "select a single subvolume to map",
            one(Kind::Text, "subvol", "the subvolume number or name"),
        )
}

/// What is mapped: the maps of the volume and their components, one column for each.
struct Job<'a> {
    env: &'a Env,
    volume: SourceVolume,
    surface: SurfaceFile,
    /// The map and the component of each column.
    columns: Vec<(usize, usize)>,
    libm: Libm,
}

/// The columns with their names' ending, and what else the options ask for.
#[derive(Default)]
struct Mapped {
    columns: Vec<Vec<f32>>,
    ending: &'static str,
    /// `-ribbon-constrained`: which vertices have no data.
    bad: Vec<bool>,
    /// `-output-weights`.
    shown: Option<VolumeFile>,
    /// Whether the columns have palettes (the dilation gives them the ones they do not have yet).
    with_palettes: bool,
}

impl Job<'_> {
    fn metric(&self, mapped: Vec<Vec<f32>>, ending: &str, palettes: bool) -> MetricFile {
        let mut out =
            MetricFile::from_columns(mapped, self.surface.vertices(), self.surface.structure());
        for (to, &(map, component)) in self.columns.iter().enumerate() {
            let mut name = self.volume.map_name(map).to_owned();
            if self.volume.components != 1 {
                name.push_str(&format!(" component {component}"));
            }
            name.push_str(ending);
            if palettes {
                out.describe_column(to, &name, Palette::default());
            } else {
                out.name_column(to, &name);
            }
        }
        out
    }

    fn points(&self) -> &[Vec3] {
        self.surface.coordinates().as_chunks::<3>().0
    }

    /// Each column from its map's values.
    fn each_column(
        &self,
        how: Interpolation,
        events: &mut Events,
        each: impl Fn(&Sampler<'_>) -> Vec<f32> + Sync,
    ) -> Vec<Vec<f32>> {
        let all: Vec<(Vec<f32>, Events)> = self
            .columns
            .par_iter()
            .map(|&(map, component)| {
                let mut events = Events::new(self.env.mode);
                let sampler = self.volume.sampler(map, component, how, &mut events);
                (each(&sampler), events)
            })
            .collect();
        all.into_iter()
            .map(|(column, more)| {
                events.append(more);
                column
            })
            .collect()
    }
}

/// What is left to do once the files are taken out of the call.
type Work<'a> = Box<dyn FnOnce(&mut Events) -> Result<Mapped, Error> + Send + 'a>;

/// The method the options name, of those that take a value at each vertex.
fn interpolation(call: &Call<'_, '_>) -> Result<Option<Interpolation>, Error> {
    let methods = [
        ("-trilinear", Some(Interpolation::Trilinear)),
        ("-enclosing", Some(Interpolation::Enclosing)),
        (RIBBON, None),
        ("-cubic", Some(Interpolation::Cubic)),
        (MYELIN, None),
    ];
    let mut given = methods
        .into_iter()
        .filter(|(switch, _)| call.args.option(switch).is_some());
    let (_, method) = given
        .next()
        .ok_or_else(|| Error::new("no mapping method specified"))?;
    if given.next().is_some() {
        return Err(Error::new("more than one mapping method specified"));
    }
    Ok(method)
}

fn run(call: &mut Call<'_, '_>) -> Result<(), Error> {
    let volume = call.take_volume("volume");
    let surface = call.take_surface("surface");
    let map = match call.args.option("-subvol-select") {
        None => None,
        Some(option) => Some(
            volume
                .map_index(option.text("subvol"))
                .ok_or_else(|| Error::new("invalid column specified"))?,
        ),
    };
    let method = interpolation(call)?;
    let maps = map.map_or(0..volume.maps, |k| k..k + 1);
    let env = call.env;
    let job = &Job {
        env,
        columns: maps
            .flat_map(|map| (0..volume.components).map(move |component| (map, component)))
            .collect(),
        volume,
        surface,
        libm: Libm::quiet(env.mode),
    };
    let work: Work<'_> = if let Some(how) = method {
        Box::new(move |events| Ok(at_vertices(job, how, events)))
    } else if call.args.option(MYELIN).is_some() {
        let options = call.args.option(MYELIN).cloned().unwrap_or_default();
        let roi = call.take_volume(&format!("{MYELIN}/ribbon-roi"));
        let thickness = call.take_metric(&format!("{MYELIN}/thickness"));
        Box::new(move |events| myelin(job, options, roi, thickness, events))
    } else {
        let ribbon = RibbonJob::from_call(call)?;
        Box::new(move |events| ribbon.run(job, events))
    };
    let threads = resolve_threads(env.threads);
    let mapped = call
        .with_events(|events| with_threads(threads, || work(events)))
        .map_err(|e| Error::new(e.to_string()))??;
    let vertices = job.surface.vertices();
    let structure = job.surface.structure();
    let out = job.metric(mapped.columns, mapped.ending, mapped.with_palettes);
    call.set_output("metric-out", Data::Metric(out));
    if let Some(volume) = mapped.shown {
        let switch = format!("{RIBBON}/-output-weights");
        call.set_option_output(&switch, "weights-out", Data::Volume(volume));
    }
    if !mapped.bad.is_empty() {
        let bad = MetricFile::from_columns(vec![as_metric(&mapped.bad)], vertices, structure);
        let switch = format!("{RIBBON}/-bad-vertices-out");
        call.set_option_output(&switch, "roi-out", Data::Metric(bad));
    }
    Ok(())
}

fn as_metric(marks: &[bool]) -> Vec<f32> {
    marks.iter().map(|&b| f32::from(u8::from(b))).collect()
}

// ---- a value at each vertex --------------------------------------------------------------------

fn at_vertices(job: &Job<'_>, how: Interpolation, events: &mut Events) -> Mapped {
    let space = &job.volume.space;
    let places: Vec<Vec3> = job
        .points()
        .par_iter()
        .with_min_len(AT_A_TIME)
        .map(|&p| space.to_index(p))
        .collect();
    let columns = job.each_column(how, events, |sampler| {
        places
            .par_iter()
            .with_min_len(AT_A_TIME)
            .map(|&p| sampler.at(p))
            .collect()
    });
    Mapped {
        columns,
        ending: match how {
            Interpolation::Cubic => " cubic",
            Interpolation::Trilinear => " trilinear",
            Interpolation::Enclosing => " enclosing voxel",
        },
        ..Mapped::default()
    }
}

// ---- the ribbon --------------------------------------------------------------------------------

/// `-ribbon-constrained` with its files and settings.
struct RibbonJob {
    inner: SurfaceFile,
    outer: SurfaceFile,
    roi: Option<SourceVolume>,
    /// Whether the region's values are weights.
    weighted: bool,
    dilation: Option<(f32, DilationMethod)>,
    divisions: usize,
    thin: bool,
    gaussian: Option<f32>,
    interpolate: Option<Interpolation>,
    /// The vertex whose weights are asked for.
    shown: Option<i32>,
    /// The text file with all weights.
    text: Option<String>,
}

impl RibbonJob {
    fn from_call(call: &mut Call<'_, '_>) -> Result<RibbonJob, Error> {
        let options = call.args.option(RIBBON).cloned().unwrap_or_default();
        let number =
            |switch: &str, name: &str| options.option(switch).map(|o| o.double(name) as f32);
        let distance = number("-dilate-missing", "dist");
        if distance.is_some_and(|d| d.is_nan() || d < 0.0) {
            return Err(Error::new("dilate distance must not be negative or NaN"));
        }
        let nearest = |o: &Parsed| o.option("-nearest").is_some();
        let method = if options.option("-dilate-missing").is_some_and(nearest) {
            DilationMethod::Nearest
        } else {
            DilationMethod::Weighted
        };
        // (the original keeps the lower 32 bits)
        let divisions = options
            .option("-voxel-subdiv")
            .map_or(3, |o| o.integer("subdiv-num") as i32);
        if divisions < 1 {
            return Err(Error::new("invalid number of subdivisions specified"));
        }
        let gaussian = number("-gaussian", "scale");
        if gaussian.is_some_and(|scale| scale.is_nan() || scale <= 0.0) {
            return Err(Error::new("gaussian scale must be positive"));
        }
        let interpolate = match options.option("-interpolate").map(|o| o.text("method")) {
            None => None,
            Some("CUBIC") => Some(Interpolation::Cubic),
            Some("TRILINEAR") => Some(Interpolation::Trilinear),
            Some("ENCLOSING_VOXEL") => Some(Interpolation::Enclosing),
            Some(_) => return Err(Error::new("unrecognized volume interpolation method")),
        };
        let shown = options
            .option("-output-weights")
            .map(|o| o.integer("vertex") as i32);
        let text = options
            .option("-output-weights-text")
            .map(|o| o.text("text-out").to_owned());
        if interpolate.is_some() && (shown.is_some() || text.is_some()) {
            return Err(Error::new(
                "-output-weights options are incompatible with -interpolate",
            ));
        }
        let region = options.option("-volume-roi");
        Ok(RibbonJob {
            inner: call.take_surface(&format!("{RIBBON}/inner-surf")),
            outer: call.take_surface(&format!("{RIBBON}/outer-surf")),
            roi: region.map(|_| call.take_volume(&format!("{RIBBON}/-volume-roi/roi-volume"))),
            weighted: region.is_some_and(|o| o.option("-weighted").is_some()),
            dilation: distance.map(|d| (d, method)),
            divisions: divisions as usize,
            thin: options.option("-thin-columns").is_some(),
            gaussian,
            interpolate,
            shown,
            text,
        })
    }

    fn run(self, job: &Job<'_>, events: &mut Events) -> Result<Mapped, Error> {
        let (surface, space) = (&job.surface, &job.volume.space);
        if !same_mesh(surface, &self.outer) || !same_mesh(surface, &self.inner) {
            return Err(Error::new("all surfaces must have vertex correspondence"));
        }
        if self
            .roi
            .as_ref()
            .is_some_and(|roi| !roi.space.matches(space))
        {
            return Err(Error::new(
                "roi volume is not in the same volume space as input volume",
            ));
        }
        let vertices = surface.vertices();
        let shown = match self.shown {
            None => None,
            Some(v) => Some(
                usize::try_from(v)
                    .ok()
                    .filter(|&v| v < vertices)
                    .ok_or_else(|| Error::new("invalid vertex for voxel weights output"))?,
            ),
        };
        fits_in_32_bits(space)?;
        let ribbon = Ribbon::new(
            &self.inner,
            &self.outer,
            space,
            self.roi.as_ref().map(|roi| roi.frame(0, 0)),
            self.divisions,
            self.thin,
            job.env.mode.fix(),
        );
        let mut mapped = if let Some(how) = self.interpolate {
            let (points, met) = ribbon.points();
            drop(ribbon);
            outside_of_int(met, events);
            self.interpolated(job, &points, how, events)
        } else {
            let (mut weights, met) = ribbon.weights();
            drop(ribbon);
            outside_of_int(met, events);
            if self.weighted
                && let Some(roi) = &self.roi
            {
                let roi = roi.frame(0, 0);
                for (voxel, weight) in &mut weights.list {
                    *weight *= roi[*voxel as usize];
                }
            }
            if let Some(scale) = self.gaussian {
                self.weigh_by_distance(job, &mut weights, scale, events)?;
            }
            let mut mapped = weighted_means(job, &weights);
            if let Some(v) = shown {
                let mut volume = vec![0.0; space.count() as usize];
                for &(voxel, weight) in weights.of(v) {
                    volume[voxel as usize] = weight;
                }
                mapped.shown = Some(VolumeFile::new(space.clone(), volume));
            }
            if let Some(name) = &self.text {
                write_weights(job, name, &weights)?;
            }
            mapped
        };
        if let Some((distance, method)) = self.dilation {
            let request = Request {
                surface,
                distance,
                method,
                exponent: 6.0,
                areas: None,
                old_cutoff: false,
                data: None,
            };
            let bad = as_metric(&mapped.bad);
            let given: Vec<&[f32]> = mapped.columns.iter().map(Vec::as_slice).collect();
            let (new, changed) = dilated(request, job.env.mode, &given, &Bad::Region(&bad));
            for (defect, changed) in changed {
                let what = if changed == 1 { "vertex" } else { "vertices" };
                events.defect(defect, format!("{changed} {what}"));
            }
            mapped.columns = new;
            mapped.with_palettes = true;
        }
        Ok(mapped)
    }

    /// The distance between the two surfaces at each vertex.
    fn thickness(&self) -> Vec<f32> {
        let [a, b] = [&self.inner, &self.outer].map(|s| s.coordinates().as_chunks::<3>().0);
        a.iter().zip(b).map(|(&a, &b)| length(sub(a, b))).collect()
    }

    /// `-gaussian`: a voxel counts less the farther it is from the surface.
    fn weigh_by_distance(
        &self,
        job: &Job<'_>,
        weights: &mut ByVertex<(u32, f32)>,
        scale: f32,
        events: &mut Events,
    ) -> Result<(), Error> {
        let space = &job.volume.space;
        let thickness = self.thickness();
        let mut most = thickness[0];
        for &t in &thickness[1..] {
            if t > most {
                most = t;
            }
        }
        let limit = most * scale * 3.0;
        if limit <= 0.0 {
            return Err(Error::new("exact limit must be positive"));
        }
        let mode = events.mode();
        let quick = Quick::new(job.surface.coordinates(), job.surface.triangle_list(), mode);
        let defects = quick.defects();
        let near = if !defects.is_empty() || quick.closest().is_endless() {
            None
        } else {
            near_distances(&quick, space, weights, limit)
        };
        drop(quick);
        let distances = match near {
            Some(distances) => distances,
            None => {
                let voxels = || weights.list.iter().map(|&(voxel, _)| voxel);
                let from_volume = |mode| distances_from(&job.surface, space, limit, mode);
                let done = from_volume(mode)?;
                if done.endless {
                    events.defect(&WB_19, "");
                }
                let mut strays: Vec<u32> = voxels().filter(|&v| done.is_stray(v)).collect();
                strays.sort_unstable();
                strays.dedup();
                if !strays.is_empty() {
                    let s = if strays.len() == 1 { "" } else { "s" };
                    events.defect(&WB_40, format!("{} voxel{s}", strays.len()));
                }
                if !defects.is_empty() {
                    let other = from_volume(other_mode(mode))?;
                    // (WB-40 aside, which has a name of its own)
                    let differs = |v: u32| {
                        let [a, b] = [&done, &other].map(|d| match d.is_stray(v) {
                            true => limit,
                            false => d.frame[v as usize],
                        });
                        a.to_bits() != b.to_bits()
                    };
                    if voxels().any(differs) {
                        defects.iter().for_each(|d| events.defect(d, ""));
                    }
                }
                let distances: Vec<f32> = voxels().map(|v| done.frame[v as usize]).collect();
                distances
            }
        };
        let mut at = 0;
        for (v, thick) in thickness.iter().enumerate() {
            for (_, weight) in weights.of_mut(v) {
                *weight *= bell(distances[at], thick * scale, &job.libm);
                at += 1;
            }
        }
        Ok(())
    }

    /// `-interpolate`: means of the values at points inside the polyhedra.
    fn interpolated(
        &self,
        job: &Job<'_>,
        points: &ByVertex<Point>,
        how: Interpolation,
        events: &mut Events,
    ) -> Mapped {
        let space = &job.volume.space;
        let roi = self.roi.as_ref().filter(|_| self.weighted).map(|roi| {
            let how = if how == Interpolation::Enclosing {
                how
            } else {
                Interpolation::Trilinear
            };
            (roi, roi.sampler(0, 0, how, events))
        });
        let gaussian = self.gaussian.map(|scale| {
            let measure = Distances::new(&job.surface, events);
            (scale, measure, self.thickness())
        });
        // the places in voxels and the weights are the same for every column
        let parts: Vec<(Vec<(Vec3, f32)>, bool)> = (0..points.vertices().div_ceil(AT_A_TIME))
            .into_par_iter()
            .map_init(<[QuickScratch; 2]>::default, |scratch, part| {
                let from = part * AT_A_TIME;
                let (mut out, mut met) = (Vec::new(), false);
                for v in from..(from + AT_A_TIME).min(points.vertices()) {
                    for p in points.of(v) {
                        let mut weight = f32::from(p.weight);
                        if let Some((roi, sampler)) = &roi {
                            weight *= sampler.at(roi.space.to_index(p.at));
                        }
                        if let Some((scale, measure, thickness)) = &gaussian {
                            let d = measure.at(p.at, scratch, &mut met);
                            weight *= bell(d, thickness[v] * scale, &job.libm);
                        }
                        out.push((space.to_index(p.at), weight));
                    }
                }
                (out, met)
            })
            .collect();
        if let Some((_, measure, _)) = &gaussian
            && parts.iter().any(|p| p.1)
        {
            measure
                .quick
                .defects()
                .iter()
                .for_each(|d| events.defect(d, ""));
        }
        let totals: Vec<f64> = {
            let mut all = parts.iter().flat_map(|p| &p.0);
            (0..points.vertices())
                .map(|v| {
                    let mine = all.by_ref().take(points.of(v).len());
                    mine.fold(0.0, |sum, (_, w)| sum + f64::from(*w))
                })
                .collect()
        };
        let firsts: Vec<usize> = parts
            .iter()
            .scan(0, |at, p| {
                let first = *at;
                *at += p.0.len();
                Some(first)
            })
            .collect();
        let columns = job.each_column(how, events, |sampler| {
            parts
                .par_iter()
                .enumerate()
                .flat_map_iter(|(part, (list, _))| {
                    let from = part * AT_A_TIME;
                    let first = firsts[part];
                    let totals = &totals;
                    (from..(from + AT_A_TIME).min(points.vertices())).map(move |v| {
                        let total = totals[v];
                        // (weights that are no numbers are not above 0)
                        let has_data = total > 0.0;
                        if !has_data {
                            return 0.0;
                        }
                        let at = points.start(v) - first;
                        let mine = &list[at..at + points.of(v).len()];
                        let value = inside_mean::<f32, f64>(mine, sampler, total);
                        if value.is_nan() {
                            inside_mean::<X86<f32>, X86<f64>>(mine, sampler, total)
                        } else {
                            value
                        }
                    })
                })
                .collect()
        });
        Mapped {
            columns,
            ending: "",
            bad: totals.iter().map(|t| t.is_nan() || *t <= 0.0).collect(),
            ..Mapped::default()
        }
    }
}

/// The voxels' places fit into the 32 bits they are kept in.
fn fits_in_32_bits(space: &VolumeSpace) -> Result<(), Error> {
    u32::try_from(space.count())
        .map(drop)
        .map_err(|_| Error::new("larmorx: this method takes a volume of at most 4294967295 voxels"))
}

/// Says that places of vertices were beyond what a 32-bit integer holds.
fn outside_of_int(met: usize, events: &mut Events) {
    if met > 0 {
        let what = if met == 1 { "vertex" } else { "vertices" };
        events.defect(&WB_23, format!("{met} {what}"));
    }
}

/// Each column's weighted means of the voxels; a vertex without weight has no data.
fn weighted_means(job: &Job<'_>, weights: &ByVertex<(u32, f32)>) -> Mapped {
    fn mean<N: Number>(list: &[(u32, f32)], frame: &[f32], total: f32) -> f32 {
        let mut sum = N::of(0.0);
        for &(voxel, weight) in list {
            sum = sum + N::of(weight) * N::of(frame[voxel as usize]);
        }
        (sum / N::of(total)).single()
    }
    let totals: Vec<f32> = (0..weights.vertices())
        .into_par_iter()
        .with_min_len(AT_A_TIME)
        .map(|v| weights.of(v).iter().fold(0.0, |sum, (_, w)| sum + w))
        .collect();
    let columns = job
        .columns
        .par_iter()
        .map(|&(map, component)| {
            let frame = job.volume.frame(map, component);
            totals
                .par_iter()
                .with_min_len(AT_A_TIME)
                .enumerate()
                .map(|(v, &total)| {
                    if total == 0.0 {
                        return 0.0;
                    }
                    let list = weights.of(v);
                    let value = mean::<f32>(list, frame, total);
                    if value.is_nan() {
                        mean::<X86<f32>>(list, frame, total)
                    } else {
                        value
                    }
                })
                .collect()
        })
        .collect();
    Mapped {
        columns,
        ending: " ribbon constrained",
        bad: totals.iter().map(|&t| t == 0.0).collect(),
        ..Mapped::default()
    }
}

/// `exp(-(distance / sigma)^2 / 2)` in single precision.
#[inline(always)]
fn bell(distance: f32, sigma: f32, libm: &Libm) -> f32 {
    let v = distance / sigma;
    let share = libm.expf(-v * v / 2.0);
    if share.is_nan() {
        // (x86's: of (-v) v the first one, whatever order the compiler multiplies in)
        let v = X86::<f32>::of(distance) / X86::<f32>::of(sigma);
        return f32::from_bits(v.single().to_bits() ^ 1 << 31);
    }
    share
}

/// Whether numbers are the same, NaN included; a distance's sign does not count.
fn same_bits(a: &[f32], b: &[f32]) -> bool {
    a.iter()
        .zip(b)
        .all(|(a, b)| a.abs().to_bits() == b.abs().to_bits())
}

/// The distances of points to a surface, with what is to be said about them.
struct Distances<'a> {
    quick: Quick<'a>,
    /// The other answer to WB-11 and WB-25, where a triangle can have it.
    other: Option<Quick<'a>>,
}

impl<'a> Distances<'a> {
    fn new(surface: &'a SurfaceFile, events: &mut Events) -> Distances<'a> {
        let (points, triangles) = (surface.coordinates(), surface.triangle_list());
        let quick = Quick::new(points, triangles, events.mode());
        if quick.closest().is_endless() {
            events.defect(&WB_19, "");
        }
        let other = quick.other(points, triangles);
        Distances { quick, other }
    }

    /// The distance of a point; `met` is set where WB-11 or WB-25 changes it.
    #[inline(always)]
    fn at(&self, p: Vec3, scratch: &mut [QuickScratch; 2], met: &mut bool) -> f32 {
        let of = |quick: &Quick<'_>, scratch: &mut QuickScratch| {
            let found = quick.search(p, None, Needs::Distance, scratch);
            found.map_or(f32::NAN, |f| f.0)
        };
        let distance = of(&self.quick, &mut scratch[0]);
        if let Some(other) = &self.other {
            *met |= !same_bits(&[distance], &[of(other, &mut scratch[1])]);
        }
        distance
    }
}

/// The distances of the weights' voxels to a surface when all are below `limit`: those are the
/// distances the original's volume holds, without the rest of it.
fn near_distances(
    quick: &Quick<'_>,
    space: &VolumeSpace,
    weights: &ByVertex<(u32, f32)>,
    limit: f32,
) -> Option<Vec<f32>> {
    let parts: Option<Vec<Vec<f32>>> = weights
        .list
        .par_chunks(AT_A_TIME)
        .map_init(QuickScratch::default, |scratch, list| {
            list.iter()
                .map(|&(voxel, _)| {
                    let p = space.to_space(space.voxel(voxel as usize));
                    let (d, nearest) = quick.search(p, None, Needs::Distance, scratch)?;
                    // it asks for the voxels nearer to a vertex than a little above the limit
                    let corners = quick.closest().corners(nearest.triangle);
                    let asked = corners.iter().any(|&c| length(sub(p, c)) < limit);
                    (d < limit && asked).then_some(d)
                })
                .collect()
        })
        .collect();
    parts.map(|parts| parts.concat())
}

/// The text of `-output-weights-text`: a line for each vertex, with the count of its voxels and the
/// indices and the weight of each.
fn write_weights(job: &Job<'_>, name: &str, weights: &ByVertex<(u32, f32)>) -> Result<(), Error> {
    let space = &job.volume.space;
    let failed = || Error::new(format!("failed to open output textfile '{name}'"));
    let path = check_writable(&job.env.dir, name).map_err(|_| failed())?;
    let written = output::write(&path, |out| {
        for v in 0..weights.vertices() {
            let list = weights.of(v);
            write!(out, "{v}, {}", list.len())?;
            for &(voxel, weight) in list {
                let [i, j, k] = space.voxel(voxel as usize);
                write!(out, ", {i}, {j}, {k}, {}", ostream(f64::from(weight)))?;
            }
            writeln!(out)?;
        }
        Ok(())
    });
    written.map_err(|_| failed())
}

/// The weighted mean of a volume's values at places: each product in single precision, their sum in
/// double.
#[inline(always)]
fn inside_mean<N: Number, D: Number>(
    list: &[(Vec3, f32)],
    sampler: &Sampler<'_>,
    total: f64,
) -> f32 {
    let mut sum = D::of(0.0);
    for &(place, weight) in list {
        // (of two that are no numbers the original's compiler keeps the new one)
        sum = D::of((N::of(sampler.at(place)) * N::of(weight)).single()) + sum;
    }
    (sum / D::of_double(total)).single()
}

// ---- myelin ------------------------------------------------------------------------------------

/// `-myelin-style`: the voxels of a cylinder around each vertex, along its normal.
fn myelin(
    job: &Job<'_>,
    options: Parsed,
    roi: SourceVolume,
    mut thickness: MetricFile,
    events: &mut Events,
) -> Result<Mapped, Error> {
    let sigma = options.double("sigma") as f32;
    let old = options.option("-legacy-bug").is_some();
    let space = &job.volume.space;
    if !roi.space.matches(space) {
        return Err(Error::new(
            "roi volume is not in the same volume space as input volume",
        ));
    }
    let vertices = job.surface.vertices();
    let fix = events.fix();
    let mut thick = if thickness.columns() == 0 {
        Vec::new()
    } else {
        thickness.take_column(0)
    };
    if thick.len() != vertices {
        // the original reads on behind the metric's values
        let detail = format!("{} values, {vertices} vertices", thick.len());
        events.defect(&WB_24, detail);
        if fix {
            return Err(Error::new(
                "thickness metric has a different number of vertices than the surface",
            ));
        }
        thick.resize(vertices, 0.0);
    }
    fits_in_32_bits(space)?;
    // (the region's own grid, which may be a thousandth off the volume's)
    let grid = &roi.space;
    let mask = roi.frame(0, 0);
    let points = job.points();
    let normals = vertex_normals(points, job.surface.triangles());
    let [i, j, k, _] = grid.sform.columns();
    let across = |a: Vec3, b: Vec3| normalize(cross(a, b)).0;
    // how many voxels a millimetre reaches along each axis at most
    let range = [
        (1.0 / dot(i, across(j, k))).abs(),
        (1.0 / dot(j, across(k, i))).abs(),
        (1.0 / dot(k, across(i, j))).abs(),
    ];
    let falling = -1.0 / (2.0 * sigma * sigma);
    let list = |v: usize, met: &mut bool, out: &mut Vec<(u32, f32)>| {
        let (p, normal, thick) = (points[v], normals[v], thick[v]);
        let at = grid.to_index(p);
        // the corner of the cylinder; the old rule took too small a box
        let corner = if old {
            thick
        } else {
            thick * 5.0f32.sqrt() / 2.0
        };
        let [is, js, ks]: [(i64, i64); 3] = std::array::from_fn(|a| {
            let room = range[a] * corner;
            voxels_between(at[a] - room, at[a] + room, grid.dims[a], fix, met)
        });
        let first = out.len();
        let mut total = 0.0f64;
        for k in ks.0..ks.1 {
            for j in js.0..js.1 {
                for i in is.0..is.1 {
                    let away = sub(grid.to_space([i, j, k]), p);
                    if dot(normal, away).abs() < 0.5 * thick
                        && (old || length(cross(normal, away)) < thick)
                    {
                        let voxel = grid.index([i, j, k]);
                        if mask[voxel] > 0.0 {
                            let weight = job.libm.expf(dot(away, away) * falling);
                            out.push((voxel as u32, weight));
                            total += f64::from(weight);
                        }
                    }
                }
            }
        }
        for (_, weight) in &mut out[first..] {
            *weight = (f64::from(*weight) / total) as f32;
        }
    };
    let parts: Vec<(_, _, usize)> = (0..vertices.div_ceil(AT_A_TIME))
        .into_par_iter()
        .map(|part| {
            let from = part * AT_A_TIME;
            let (mut counts, mut out, mut met) = (Vec::new(), Vec::new(), 0);
            for v in from..(from + AT_A_TIME).min(vertices) {
                let (before, mut undefined) = (out.len(), false);
                list(v, &mut undefined, &mut out);
                met += usize::from(undefined);
                counts.push((out.len() - before) as u32);
            }
            (counts, out, met)
        })
        .collect();
    outside_of_int(parts.iter().map(|p| p.2).sum(), events);
    let weights = ByVertex::joined(parts.into_iter().map(|(a, b, _)| (a, b)).collect());
    fn sum<N: Number, D: Number>(list: &[(u32, f32)], frame: &[f32]) -> f32 {
        let mut all = D::of(0.0);
        for &(voxel, weight) in list {
            all = all + D::of((N::of(weight) * N::of(frame[voxel as usize])).single());
        }
        all.single()
    }
    let columns = job
        .columns
        .par_iter()
        .map(|&(map, component)| {
            let frame = job.volume.frame(map, component);
            (0..vertices)
                .into_par_iter()
                .with_min_len(AT_A_TIME)
                .map(|v| {
                    let value = sum::<f32, f64>(weights.of(v), frame);
                    if value.is_nan() {
                        sum::<X86<f32>, X86<f64>>(weights.of(v), frame)
                    } else {
                        value
                    }
                })
                .collect()
        })
        .collect();
    Ok(Mapped {
        columns,
        ending: " myelin style",
        ..Mapped::default()
    })
}

#[cfg(test)]
mod tests {
    use super::bell;
    use larmorx_core::defects::UpstreamDefects;
    use larmorx_core::math::Libm;

    /// A vertex whose two places are one has no width: the share of a voxel at distance 0 is the NaN of x86-64 with its
    /// sign turned; of one farther away nothing.
    #[test]
    fn a_bell_without_a_width() {
        for mode in [UpstreamDefects::Reproduce, UpstreamDefects::Fix] {
            let libm = Libm::quiet(mode);
            assert_eq!(bell(0.0, 0.0, &libm).to_bits(), 0x7fc0_0000);
            assert_eq!(bell(f32::NAN, 1.0, &libm).to_bits(), 0xffc0_0000);
            assert_eq!(bell(1.0, 0.0, &libm), 0.0);
            assert_eq!(bell(0.0, 1.0, &libm), 1.0);
        }
    }
}
