// SPDX-License-Identifier: Apache-2.0
//! `mris_place_surface` (`specs/freesurfer-mris-place-surface.md`, `specs/mris_place_surface.md`): the white surface moved to where the
//! image changes from white to gray matter, the pial one to where gray matter ends, no face through another.
//!
//! Four times, each time with a finer smoothing: every vertex looks along its normal for the intensity it shall stand at ([`targets`]),
//! then all move in steps ([`position`]): pulled towards it ([`pull`]), held together by springs, stopped by faces in the way ([`moves`]).
//! The result depends on the last bit of every number, so the arithmetic is FreeSurfer's, operation by operation; how the work is laid out
//! is larmorx's own.

use std::time::Instant;

use larmorx_core::defects::FS_1866;
use larmorx_fs_core::labels::Label;
use larmorx_fs_core::mri::types;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::patches::Patches;
use larmorx_fs_surf::shape::{Four, Shape, columns, fours};
use larmorx_fs_surf::threads::team;
use larmorx_fs_surf::{Columns, positions, read, write};

mod annotation;
mod buckets;
mod grid;
mod maps;
mod moves;
mod options;
mod packs;
mod position;
mod prepare;
mod profile;
mod pull;
mod quality;
mod stats;
mod still;
mod targets;

use annotation::Annotation;
use grid::{Grid, Voxel, Way};
use options::{Kind, Map, Options, parse};
use position::Scale;
use prepare::{Prepared, Volumes};
use pull::{Field, Other, Terms};
use stats::Stats;
use still::{Midline, Segmentation};
use targets::{Image, Rules, Target};

const PROGRAM: &str = "mris_place_surface";
const HELP: &[u8] = include_bytes!("help.txt");

/// The voxels frozen by hand.
const FROZEN: i32 = 247;
/// The first scale's smoothing, mm.
const FIRST_SIGMA: f64 = 2.0;

fn text(format: &str, v: f64) -> String {
    String::from_utf8_lossy(&larmorx_fs_core::clib::printf::sprintf_f64(
        format.as_bytes(),
        v,
    ))
    .into_owned()
}

/// The end of a call that asks for something not written yet.
fn later(p: &mut Process, what: &str) -> Stop {
    let t = format!("{PROGRAM}: larmorx does not do {what} yet");
    match p.error_exit(codes::UNSUPPORTED, t.as_bytes()) {
        Err(stop) => stop,
        Ok(()) => Stop::Exit(1),
    }
}

/// A line made of texts and names.
fn say(p: &mut Process, parts: &[&[u8]]) {
    let mut line = parts.concat();
    line.push(b'\n');
    p.put_out(&line);
}

/// The end of a call that lacks something.
fn refuse(p: &mut Process, what: &str) -> Stop {
    p.put_out(format!("ERROR: {what}\n").as_bytes());
    Stop::Exit(1)
}

/// A thing that was read, or the program's end after its message.
fn needed<T>(thing: Option<T>) -> Result<T, Stop> {
    thing.ok_or(Stop::Exit(1))
}

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let started = Instant::now();
    // T:start
    let (versions, left) = p.handle_version_option(argv, PROGRAM.as_bytes());
    if versions > 0 && left.len() == 1 {
        return Ok(0);
    }
    if left.len() <= 1 {
        p.put_out(HELP);
        return Ok(1);
    }
    p.diag_init();
    // (the program shows its library's lines whatever the environment says: observed)
    p.gdiag |= larmorx_fs_core::mri::geom::DIAG_SHOW;
    let o = parse(p, &left[1..])?;
    if let Some((map, args)) = &o.map {
        let threads = o.threads.max(1) as usize;
        return match map {
            Map::Curvature => maps::curvature(p, args, threads),
            Map::Area => maps::area(p, args, threads),
            Map::Thickness => maps::thickness(p, args, threads),
        };
    }
    let Some(kind) = o.kind else {
        return Err(refuse(p, "must specify surface type --white or --pial"));
    };
    let Some(input) = &o.input else {
        return Err(refuse(p, "no input surface set"));
    };
    let Some(output) = &o.output else {
        return Err(refuse(p, "no output surface set"));
    };
    if kind == Kind::Pial && o.other_surface.is_none() {
        return Err(refuse(
            p,
            "must supply a repulse surface when placing pial surface",
        ));
    }
    if o.pinned.is_some() && o.white_surface.is_none() {
        return Err(refuse(p, "must spec --white-surf with --pin-medial-wall"));
    }
    if o.check_only {
        return Ok(0);
    }
    let version = larmorx_fs_core::version::VERSION;
    let folder = std::env::current_dir().unwrap_or_default();
    let subjects = p.env.get("SUBJECTS_DIR").unwrap_or(b"(null)").to_vec();
    p.put_out(format!("{version}\n{version}\n\ncd {}\n", folder.display()).as_bytes());
    say(p, &[b"setenv SUBJECTS_DIR ", &subjects]);
    for a in argv {
        p.put_out(&[&a[..], b" "].concat());
    }
    p.put_out(b"\n\n");
    let Some(stats) = o.stats else {
        return Err(later(p, "the intensities' statistics itself (--adgws-in)"));
    };
    let Some(volume) = &o.volume else {
        return Err(later(p, "a placement without --invol"));
    };
    let threads = o.threads.max(1) as usize;

    say(p, &[b"Reading in input surface ", input]);
    let mut surface = needed(read::mris_read(p, input, true)?)?;
    let mut s = Shape::measured(p, &surface, threads)?;
    s.set_hops(p, 2)?;
    s.measure(p)?;
    if o.smooth > 0 {
        p.put_out(
            format!(
                "Smoothing surface before ripping with {} iterations\n",
                o.smooth
            )
            .as_bytes(),
        );
        s.average_positions(o.smooth);
    } else {
        p.put_out(b"Not smoothing input surface\n");
    }
    s.measure(p)?;
    s.remove_crossings(p);
    s.measure(p)?;
    // T:surface
    quality::tell(p, &s);
    // T:quality

    let beside = |p: &mut Process, name: &Option<Vec<u8>>, what: &str| match name {
        None => Ok(None),
        Some(name) => {
            say(
                p,
                &[
                    b"Reading ",
                    what.as_bytes(),
                    b" surface coordinates from ",
                    name,
                ],
            );
            let c = needed(positions::read_vertices_only(p, name)?)?;
            if c.len() != surface.mesh.vertices() {
                return Err(refuse(p, "a surface of another number of vertices"));
            }
            Ok(Some(fours(&c)))
        }
    };
    let white = beside(p, &o.white_surface, "white")?;
    let repelling = beside(p, &o.other_surface, "repulsion")?;
    let mut regions = None;
    if let Some(name) = &o.parcellation {
        say(p, &[b"Reading in aparc ", name]);
        regions = Some(needed(Annotation::read(p, name, s.vertices()))?);
    } else {
        p.put_out(b"Not reading in aparc\n");
    }
    say(p, &[b"Reading in input volume ", volume]);
    // T:v-before
    let mut brain = needed(p.mri_read_whole(volume)?)?;
    // T:v-read
    let segmentation = match &o.segmentation {
        None => None,
        Some(name) => {
            say(p, &[b"Reading in seg volume ", name]);
            let m = needed(p.mri_read_whole(name)?)?;
            // T:v-read
            let way = Way::new(p, &surface.geometry, &m)?;
            // (a target is looked for so far, and 1 mm further)
            let smallest = m.geom.xsize.min(m.geom.ysize).min(m.geom.zsize);
            let reach = (2.0 * o.farthest + 1.0) / f64::from(smallest);
            let side = o.side.unwrap_or_else(|| surface.hemisphere.code());
            let grid = Grid::new(p, &m, |v| v)?;
            Some(Segmentation::new(grid, way, side, reach))
        }
    };
    // T:v-seg
    let way = Way::new(p, &surface.geometry, &brain)?;
    let (voxel, smallest) = {
        let g = &brain.geom;
        (g.xsize, g.xsize.min(g.ysize).min(g.zsize))
    };
    let mut wm = None;
    if let Some(name) = &o.white_matter {
        say(p, &[b"Reading in wm volume ", name]);
        wm = Some(needed(p.mri_read_whole(name)?)?);
    }
    // (without a volume of the white matter nothing is prepared, and nothing written: observed)
    let volumes = match (&mut wm, &o.volume_out) {
        (Some(wm), None) => prepare::prepare(p, &mut brain, wm, kind, &stats)?,
        (Some(wm), Some(out)) => {
            let targets = prepare::by_steps(p, &mut brain, wm, kind, &stats, Some(out))?;
            if o.volume_only {
                p.put_out(b"output volume only requested so exiting now\n");
                return Ok(0);
            }
            Volumes::new(p, &brain, targets.as_ref())?
        }
        (None, _) => Volumes::new(p, &brain, None)?,
    };
    drop((brain, wm));

    // T:volumes
    // the vertices that stay
    let side = o.side.unwrap_or_else(|| surface.hemisphere.code());
    let midline = o.still && o.midline && kind == Kind::White;
    let mut run = Placement {
        o: &o,
        kind,
        side,
        stats: &stats,
        targets: vec![Target::NONE; s.vertices()],
        refused: vec![false; s.vertices()],
        frozen: vec![FROZEN],
        midline: Midline::default(),
        search_midline: midline,
        segmentation,
        white: white.unwrap_or_else(|| s.at.clone()),
        other: repelling.clone().unwrap_or_else(|| s.at.clone()),
        way,
        voxel,
        smallest: smallest.into(),
    };
    if o.still {
        p.put_out(b"Ripping frozen voxels\n");
    }
    if let Some(name) = o.movable.as_ref().filter(|_| o.still) {
        say(p, &[b"Ripping vertices not in label ", name]);
        let label = needed(p.label_read(None, name)?)?;
        let inside = within(&label, s.vertices());
        let mut n = 0;
        for (v, inside) in inside.iter().enumerate() {
            if !inside && !s.is_ripped(v) {
                s.rip(v);
                n += 1;
            }
        }
        let all = s.vertices();
        p.put_out(
            format!(
                "MRISripNotLabel() ripped {n}/{all} vertices ({} unripped)\n",
                all - n
            )
            .as_bytes(),
        );
    }
    if o.still && run.segmentation.is_none() && (midline || o.basal_ganglia || o.frozen) {
        return Err(refuse(p, "need seg for ripping"));
    }
    let held;
    let mut held_regions = None;
    if let Some(name) = o.still_surface.as_ref().filter(|_| o.still) {
        say(p, &[b"Reading in ripping surface ", name]);
        let surface = needed(read::mris_read(p, name, true)?)?;
        let mut shape = Shape::measured(p, &surface, threads)?;
        if shape.vertices() != s.vertices() {
            return Err(refuse(p, "a surface of another number of vertices"));
        }
        for v in (0..s.vertices()).filter(|&v| s.is_ripped(v)) {
            shape.rip(v);
        }
        held = Some(shape);
        if let Some(name) = &o.parcellation {
            say(p, &[b"Reading in aparc ", name, b" for ripsurf"]);
            held_regions = Some(needed(Annotation::read(p, name, s.vertices()))?);
        }
    } else {
        if o.still {
            p.put_out(b"INFO: rip surface needed but not specified, so using input surface\n");
        }
        held = None;
    }
    let regions = held_regions.as_ref().or(regions.as_ref());
    match &volumes {
        Volumes::Bytes(v) => run.hold(p, &mut s, held, regions, &v.first)?,
        Volumes::Numbers(v) => run.hold(p, &mut s, held, regions, &v.first)?,
    }

    // T:still
    let terms = run.terms(p);
    p.put_out(
        format!(
            "opt weights int={} loc=0 rep={} nspr={} curv={}\n",
            text("%g", terms.intensity.into()),
            text("%g", terms.repulsion.into()),
            text("%g", terms.normal_spring.into()),
            text("%g", terms.curvature.into())
        )
        .as_bytes(),
    );
    // (half the count, rounded: observed on an odd one)
    let middle = s.vertices().div_ceil(2);
    let of = |at: Option<&[Four]>| {
        let q = at.map_or([0.0; 4], |a| a[middle]);
        let [x, y, z] = [q[0], q[1], q[2]].map(|c| text("%g", c.into()));
        format!("({x},{y},{z})")
    };
    p.put_out(
        format!(
            "vertex {middle}: xyz = {} oxyz = {} wxzy = {} pxyz = {} \nCBVO Creating mask {}\n",
            of(Some(&s.at)),
            of(Some(&run.other)),
            of(Some(&run.white)),
            of(repelling.as_deref()),
            s.vertices()
        )
        .as_bytes(),
    );
    team(threads, || match &volumes {
        Volumes::Bytes(v) => run.place(p, &mut s, v, &terms),
        Volumes::Numbers(v) => run.place(p, &mut s, v, &terms),
    })?;

    if let Some(label) = &o.pinned {
        p.put_out(b"Pinning medial wall to white surface\n");
        let inside = within(label, s.vertices());
        for (v, inside) in inside.iter().enumerate() {
            if !inside {
                s.at[v] = run.white[v];
            }
        }
    }
    p.put_out(b"Removing intersections\n");
    // T:other
    s.remove_crossings(p);
    // T:crossings
    let minutes = started.elapsed().as_secs_f64() / 60.0;
    p.put_out(
        format!(
            "#ET# mris_place_surface {} minutes\n\n\n",
            text("%5.2f", minutes)
        )
        .as_bytes(),
    );
    say(p, &[b"Writing output to ", output]);
    // (the program adds no line of its own to the file's commands: observed)
    surface.position = columns(&s.at);
    if write::mris_write(p, &surface, output)? != 0 {
        say(p, &[b"ERROR: writing to ", output]);
        return Ok(1);
    }
    let flags = |of: &dyn Fn(usize) -> bool| -> Vec<f32> {
        let on = (0..s.vertices()).map(of);
        on.map(|f| f32::from(u8::from(f))).collect()
    };
    if let Some(name) = &o.still_out {
        say(p, &[b"Writing ripflagout to ", name]);
        write_flags(p, &flags(&|v| s.is_ripped(v)), name)?;
    }
    if let Some(name) = &o.peaks_out {
        say(p, &[b"Writing LocalMaxFoundFlag to ", name]);
        write_flags(p, &flags(&|v| run.targets[v].peak), name)?;
    }
    if let Some(name) = &o.targets_out {
        say(p, &[b"writing surface targets to ", name]);
        surface.position = Columns::from_triples(run.targets.iter().map(|t| t.at));
        write::mris_write(p, &surface, name)?;
    }
    let peak = p.vm_peak();
    p.put_out(
        format!("#VMPC# mris_place_surfaces VmPeak  {peak}\nmris_place_surface done\n").as_bytes(),
    );
    Ok(0)
}

/// A number per vertex as a volume of one row, by the volumes' own writer.
fn write_flags(p: &mut Process, flags: &[f32], name: &[u8]) -> Result<(), Stop> {
    let mut m = p.mri_alloc(flags.len() as i32, 1, 1, types::FLOAT, 1, true)?;
    m.voxels = Some(flags.iter().flat_map(|f| f.to_le_bytes()).collect());
    p.mri_write(&mut m, name, 0)?;
    Ok(())
}

/// Which of `n` vertices a label holds.
fn within(label: &Label, n: usize) -> Vec<bool> {
    let mut inside = vec![false; n];
    for point in label.points().iter().filter(|q| q.deleted == 0) {
        if let Some(i) = usize::try_from(point.vno)
            .ok()
            .and_then(|v| inside.get_mut(v))
        {
            *i = true;
        }
    }
    inside
}

/// A placement under way.
struct Placement<'a> {
    o: &'a Options,
    kind: Kind,
    side: i32,
    stats: &'a Stats,
    targets: Vec<Target>,
    /// The vertices whose last step a face forbade.
    refused: Vec<bool>,
    /// The labels no vertex may stand at, each as often as FreeSurfer's list holds it.
    frozen: Vec<i32>,
    midline: Midline,
    search_midline: bool,
    segmentation: Option<Segmentation>,
    white: Vec<Four>,
    /// The surface the targets lie near, and the pial one is pushed away from.
    other: Vec<Four>,
    way: Way,
    voxel: f32,
    smallest: f64,
}

impl Placement<'_> {
    /// The weights: a surface's kind decides the repulsions that were not given (FS-1866: FreeSurfer's some of those that were).
    fn terms(&self, p: &mut Process) -> Terms {
        let w = &self.o.weights;
        let white = self.kind == Kind::White;
        let own = if white { (5.0, 0.0) } else { (0.0, 5.0) };
        let mut given = (
            w.repulsion.unwrap_or(own.0),
            w.other_repulsion.unwrap_or(own.1),
        );
        let theirs = match self.kind {
            Kind::White => own,
            Kind::Pial if given.1 == 0.0 => (given.0, own.1),
            Kind::Pial => given,
        };
        if theirs != given {
            if p.mode().reproduce() {
                p.note(&FS_1866, "FreeSurfer's own weights in place of those given");
                given = theirs;
            } else {
                p.note(&FS_1866, "the weights given are used");
            }
        }
        Terms {
            intensity: w.intensity,
            curvature: w.curvature,
            tangential_spring: w.tangential_spring,
            normal_spring: w.normal_spring,
            repulsion: given.0,
            other_repulsion: given.1,
        }
    }

    /// Finds the vertices that stay beside the midline, the basal ganglia and frozen voxels, on the surface `held` or the placed one.
    fn hold<T: Voxel>(
        &mut self,
        p: &mut Process,
        s: &mut Shape,
        held: Option<Shape>,
        regions: Option<&Annotation>,
        volume: &Grid<T>,
    ) -> Result<(), Stop> {
        if !self.o.still {
            return Ok(());
        }
        if !(self.search_midline || self.o.basal_ganglia || self.o.frozen) {
            return Ok(());
        }
        let Some(seg) = &self.segmentation else {
            return Err(refuse(p, "need seg for ripping"));
        };
        let mut held = held;
        let keep = |s: &mut Shape, held: &mut Option<Shape>, found: Vec<usize>| {
            for v in found {
                s.rip(v);
                if let Some(h) = held {
                    h.rip(v);
                }
            }
        };
        if self.search_midline {
            p.put_out(b"Freezing midline and others\n");
            let on = held.as_ref().unwrap_or(s);
            let found = self.midline.search(
                p,
                on,
                self.side,
                seg,
                (volume, &self.way),
                &mut self.targets,
            );
            keep(s, &mut held, found);
        }
        if self.o.basal_ganglia {
            p.put_out(b"Ripping BG\n");
            let Some(regions) = regions else {
                return Err(later(p, "--rip-bg without --aparc"));
            };
            let on = held.as_ref().unwrap_or(s);
            let found = still::beside_basal_ganglia(p, on, regions, seg);
            keep(s, &mut held, found);
        }
        if self.o.frozen {
            p.put_out(b"Ripping segs (eg, WMSA, BG, frozen)\n");
            let on = held.as_ref().unwrap_or(s);
            let found = still::at_labels(p, on, &self.frozen, seg);
            keep(s, &mut held, found);
            self.frozen.push(FROZEN);
        }
        Ok(())
    }

    /// The four scales.
    fn place<T: Voxel>(
        &mut self,
        p: &mut Process,
        s: &mut Shape,
        volumes: &Prepared<T>,
        terms: &Terms,
    ) -> Result<(), Stop> {
        let mut averages = self.o.averages.unwrap_or(match self.kind {
            Kind::White => 4,
            Kind::Pial => 16,
        });
        p.put_out(format!("n_averages {averages}\n").as_bytes());
        // (the slopes are taken of the volume with 0 for 255, when it is one of bytes: the same one where there is none)
        let first = &volumes.first;
        let bright = |v: T| T::BYTES && v.number() == 255.0;
        let without = first.voxels.iter().any(|&v| bright(v)).then(|| Grid {
            size: first.size,
            voxels: (first.voxels.iter())
                .map(|&v| if bright(v) { T::of(0.0) } else { v })
                .collect(),
        });
        let slopes = without.as_ref().unwrap_or(first);
        let steepest = profile::steepest(first).max(profile::steepest(slopes));
        let field = Field {
            volume: volumes.second.as_ref().unwrap_or(&volumes.first),
            way: &{ self.way },
            voxel: self.smallest,
        };
        let other = (terms.other_repulsion > 0.0).then(|| Other {
            normal: pull::normals(s, &self.other),
            at: self.other.clone(),
        });
        let mut skin = Patches::new(&s.mesh, &s.at, s.threads);
        let mut sigma = FIRST_SIGMA;
        let mut steps = 0;
        // (the pial surface's targets are never without an average)
        let least = match self.kind {
            Kind::White => 0,
            Kind::Pial => 2,
        };
        let mut number = 0;
        while averages >= least {
            p.put_out(
                format!(
                    "Iteration {number} =========================================\nn_averages={averages}, current_sigma={}\n",
                    text("%g", sigma)
                )
                .as_bytes(),
            );
            if self.search_midline {
                p.put_out(b"Freezing midline and others\nRipping frozen voxels\nINFO: rip surface needed but not specified, so using input surface\n");
                self.hold(p, s, None, None, &volumes.first)?;
            }
            p.put_out(b"Computing target border values \n");
            let began = Instant::now();
            let image = Image {
                volume: &volumes.first,
                slopes,
                way: &{ self.way },
                segmentation: self.segmentation.as_ref(),
                voxel: self.voxel,
                steepest,
            };
            let rules = Rules {
                kind: self.kind,
                limits: match self.kind {
                    Kind::White => self.stats.white,
                    Kind::Pial => self.stats.pial,
                },
                sigma,
                farthest: 2.0 * self.o.farthest,
                side: self.side,
            };
            // T:hold
            targets::find(p, s, &self.other, &image, &rules, &mut self.targets);
            p.put_out(
                format!(
                    "MRIScomputeBorderValues_new() finished in {} min\n\n\n",
                    text("%6.4f", began.elapsed().as_secs_f64() / 60.0)
                )
                .as_bytes(),
            );
            if self.kind == Kind::White {
                targets::tell_expansion(p, s, &self.targets);
            }
            p.put_out(b"Averaging target values for 5 iterations...\n");
            targets::average(s, &mut self.targets, 5);
            // T:targets
            let g = |w: f32| text("%g", w.into());
            p.put_out(
                format!(
                    "Positioning Surface: tspring = {}, nspring = {}, spring = 0, niters = 100 l_repulse = {}, l_surf_repulse = {}, checktol = 0\n\n\nPositioning surface subiter 0\n",
                    g(terms.tangential_spring),
                    g(terms.normal_spring),
                    g(terms.repulsion),
                    g(terms.other_repulsion)
                )
                .as_bytes(),
            );
            position::position(
                p,
                s,
                &field,
                terms,
                &self.targets,
                Scale {
                    number,
                    sigma,
                    averages,
                },
                other.as_ref(),
                &mut self.refused,
                self.side,
                &mut steps,
                &mut skin,
            )?;
            p.put_out(b"  done positioning surface\n");
            sigma /= 2.0;
            number += 1;
            if averages == 0 {
                break;
            }
            averages /= 2;
        }
        Ok(())
    }
}
