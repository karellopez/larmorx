// SPDX-License-Identifier: Apache-2.0
//! `mris_place_surface` (`specs/freesurfer-mris-place-surface.md`, `specs/mris_place_surface.md`): the white surface moved to where the
//! image changes from white to gray matter, the pial one to where gray matter ends, no face through another.
//!
//! Four times, each time with a finer smoothing: every vertex looks along its normal for the intensity it shall stand at ([`targets`]),
//! then all move in steps ([`position`]): pulled towards it ([`pull`]), held together by springs, stopped by faces in the way ([`moves`]).
//! The result depends on the last bit of every number, so the arithmetic is FreeSurfer's, operation by operation; how the work is laid out
//! is larmorx's own.

use std::time::Instant;

use larmorx_fs_core::labels::Label;
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::volume::Dst;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::shape::{Four, Shape, columns, fours};
use larmorx_fs_surf::threads::team;
use larmorx_fs_surf::{Columns, positions, read, values, write};

mod annotation;
mod buckets;
mod grid;
mod moves;
mod options;
mod position;
mod pull;
mod quality;
mod stats;
mod still;
mod targets;

use annotation::Annotation;
use grid::{Grid, Voxel, Way};
use options::{Kind, Options, parse};
use position::Scale;
use pull::{Field, Other, Terms};
use stats::Stats;
use still::{Midline, Segmentation};
use targets::{Image, Rules, Target};

const PROGRAM: &str = "mris_place_surface";
const HELP: &[u8] = include_bytes!("help.txt");

/// The voxels frozen by hand.
const FROZEN: i32 = 247;
/// What the volume's preparation numbers bright voxels outside the white matter, and their border.
const BRIGHT: i32 = 130;
const BRIGHT_BORDER: i32 = 100;
/// The scales: how often the targets and the movement are repeated, and the first smoothing, mm.
const SCALES: usize = 4;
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
    let mut brain = needed(p.mri_read_whole(volume)?)?;
    let segmentation = match &o.segmentation {
        None => None,
        Some(name) => {
            say(p, &[b"Reading in seg volume ", name]);
            let m = needed(p.mri_read_whole(name)?)?;
            Some(Segmentation {
                grid: Grid::new(p, &m, |v| v)?,
                way: Way::new(p, &surface.geometry, &m)?,
            })
        }
    };
    let mut other_volume = None;
    if let Some(name) = &o.white_matter {
        say(p, &[b"Reading in wm volume ", name]);
        let mut wm = needed(p.mri_read_whole(name)?)?;
        other_volume = prepare(p, &mut brain, &mut wm, kind, &stats)?;
    }
    if let Some(name) = &o.volume_out {
        p.mri_write(&mut brain, name, 0)?;
        if o.volume_only {
            return Ok(0);
        }
    }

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
        way: Way::new(p, &surface.geometry, &brain)?,
        voxel: brain.geom.xsize,
        smallest: brain
            .geom
            .xsize
            .min(brain.geom.ysize)
            .min(brain.geom.zsize)
            .into(),
    };
    p.put_out(b"Ripping frozen voxels\n");
    if let Some(name) = o.movable.as_ref().filter(|_| o.still) {
        say(p, &[b"Ripping vertices not in label ", name]);
        let label = needed(p.label_read(None, name)?)?;
        let inside = within(&label, s.vertices());
        let mut n = 0;
        for v in 0..s.vertices() {
            if !inside[v] && !s.is_ripped(v) {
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
    let held;
    let mut held_regions = None;
    if let Some(name) = &o.still_surface {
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
        p.put_out(b"INFO: rip surface needed but not specified, so using input surface\n");
        held = None;
    }
    let deep = Prepared {
        first: Grid::<u8>::new(p, other_volume.as_ref().unwrap_or(&brain), u8::of)?,
        second: match &other_volume {
            Some(_) => Some(Grid::<u8>::new(p, &brain, u8::of)?),
            None => None,
        },
    };
    drop((brain, other_volume));
    run.hold(
        p,
        &mut s,
        held,
        held_regions.as_ref().or(regions.as_ref()),
        &deep.first,
    )?;

    // T:still
    let terms = run.terms();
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
    let middle = s.vertices() / 2;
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
    team(threads, || run.place(p, &mut s, &deep, &terms))?;

    if let Some(label) = &o.pinned {
        p.put_out(b"Pinning medial wall to white surface\n");
        let inside = within(label, s.vertices());
        for v in 0..s.vertices() {
            if !inside[v] {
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
        values::write_values(p, &surface, &flags(&|v| s.is_ripped(v)), name)?;
    }
    if let Some(name) = &o.peaks_out {
        say(p, &[b"Writing LocalMaxFoundFlag to ", name]);
        values::write_values(p, &surface, &flags(&|v| run.targets[v].peak), name)?;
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

/// The volume made simple (`specs/mris_place_surface.md` §3): the white matter no brighter than 110, bright voxels outside it out of the
/// way. For the pial surface a second volume, the targets', is made, where these are 255.
fn prepare(
    p: &mut Process,
    brain: &mut Mri,
    wm: &mut Mri,
    kind: Kind,
    stats: &Stats,
) -> Result<Option<Mri>, Stop> {
    p.mri_clip_bright_wm(brain, wm)?;
    let mut bright = p.mri_find_bright_non_wm(brain, wm)?;
    match kind {
        Kind::White => {
            p.put_out(b"Masking bright non-wm for white surface\n");
            p.mri_mask(brain, &mut bright, Dst::Src, BRIGHT, 0.0)?;
            p.mri_mask(brain, &mut bright, Dst::Src, BRIGHT_BORDER, 0.0)?;
            Ok(None)
        }
        Kind::Pial => {
            p.put_out(
                format!(
                    "Masking bright non-wm for pial surface mid_gray = {}\n",
                    text("%g", stats.middle_gray)
                )
                .as_bytes(),
            );
            p.mri_mask(
                brain,
                &mut bright,
                Dst::Src,
                BRIGHT_BORDER,
                stats.middle_gray as f32,
            )?;
            let mut targets = brain.clone();
            p.mri_mask(&mut targets, &mut bright, Dst::Src, BRIGHT, 255.0)?;
            p.mri_mask(brain, &mut bright, Dst::Src, BRIGHT, 0.0)?;
            Ok(Some(targets))
        }
    }
}

/// The volumes of a placement: the targets' and, when it is another, the movement's.
struct Prepared<T> {
    first: Grid<T>,
    second: Option<Grid<T>>,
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
    fn terms(&self) -> Terms {
        let w = &self.o.weights;
        let white = self.kind == Kind::White;
        Terms {
            intensity: w.intensity,
            curvature: w.curvature,
            tangential_spring: w.tangential_spring,
            normal_spring: w.normal_spring,
            repulsion: w.repulsion.unwrap_or(if white { 5.0 } else { 0.0 }),
            other_repulsion: w.other_repulsion.unwrap_or(if white { 0.0 } else { 5.0 }),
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
        let Some(seg) = &self.segmentation else {
            return Ok(());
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
        let slopes = Grid {
            size: volumes.first.size,
            voxels: volumes
                .first
                .voxels
                .iter()
                .map(|&v| if v.number() == 255.0 { T::of(0.0) } else { v })
                .collect(),
        };
        let field = Field {
            volume: volumes.second.as_ref().unwrap_or(&volumes.first),
            way: &{ self.way },
            voxel: self.smallest,
        };
        let other = (terms.other_repulsion > 0.0).then(|| Other {
            normal: pull::normals(s, &self.other),
            at: self.other.clone(),
        });
        let mut sigma = FIRST_SIGMA;
        let mut steps = 0;
        for number in 0..SCALES {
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
                slopes: &slopes,
                way: &{ self.way },
                segmentation: self.segmentation.as_ref(),
                voxel: self.voxel,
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
            )?;
            p.put_out(b"  done positioning surface\n");
            sigma /= 2.0;
            averages /= 2;
        }
        Ok(())
    }
}
