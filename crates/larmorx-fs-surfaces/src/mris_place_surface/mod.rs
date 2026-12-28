// SPDX-License-Identifier: Apache-2.0
//! `mris_place_surface` (`specs/freesurfer-mris-place-surface.md`, `specs/mris_place_surface.md`): the white surface moved to where the
//! image changes from white to gray matter, the pial one to where gray matter ends, no face through another.
//!
//! Four times, each time with a finer smoothing: every vertex looks along its normal for the intensity it shall stand at ([`targets`]),
//! then all move in steps ([`position`]): pulled towards it ([`pull`]), held together by springs, stopped by faces in the way ([`moves`]).
//! The result depends on the last bit of every number, so the arithmetic is FreeSurfer's, operation by operation; how the work is laid out
//! is larmorx's own.

use std::sync::OnceLock;
use std::time::Instant;

use larmorx_core::defects::{
    FS_1479, FS_1556, FS_1558, FS_1559, FS_1560, FS_1865, FS_1866, FS_2195, FS_2252, FS_2255,
    FS_2258,
};
use larmorx_fs_core::clib::strerror;
use larmorx_fs_core::files::{file_exists, has_folder, path_of};
use larmorx_fs_core::labels::Label;
use larmorx_fs_core::mri::geom::VolGeom;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::patches::Patches;
use larmorx_fs_surf::shape::{Four, Shape, columns, fours};
use larmorx_fs_surf::threads::{beside, each, pieces, team};
use larmorx_fs_surf::{Columns, Surface, positions, read, write};

mod annotation;
mod buckets;
mod contrast;
mod cover;
mod early;
mod edges;
mod fit;
mod freeze;
pub(crate) mod grid;
mod inside;
mod maps;
pub(crate) mod moves;
mod options;
mod packs;
mod points;
mod position;
mod prepare;
mod profile;
pub(crate) mod pull;
pub(crate) mod quality;
mod refine;
mod shrink;
mod spread;
pub(crate) mod stats;
mod still;
mod targets;

use crate::mris_autodet_gwstats::detect::{Given, Sides, detect};
use annotation::Annotation;
use contrast::Second;
use early::Early;
use edges::Edges;
use freeze::{Freeze, within};
use grid::{Grid, Voxel, Way};
use options::{Kind, Map, Options, parse};
use points::Points;
use position::{Scale, Stood, measure_whole};
use prepare::{Prepared, Volumes};
use pull::{Field, Other, Terms};
use refine::Refine;
use stats::Stats;
use still::Segmentation;
use targets::{Image, Rules, Target};

const PROGRAM: &str = "mris_place_surface";
const HELP: &[u8] = include_bytes!("help.txt");

/// The exit status of a program the system stopped for reading memory that is not its own.
const SEGMENTATION_FAULT: i32 = 139;
/// The exit status of a program that a check of its own stopped, and how long a path may be for FreeSurfer, bytes.
const ABORTED: i32 = 134;
const PATH_ROOM: usize = 2000;
/// The most steps of a positioning.
const STEPS: i32 = 100;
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
    let mut o = parse(p, &left[1..])?;
    if let Some((map, args)) = &o.map {
        let threads = o.threads(p);
        return match map {
            Map::Curvature => maps::curvature(p, args, threads),
            Map::Area => maps::area(p, args, threads),
            Map::Thickness => maps::thickness(p, args, threads),
            Map::Fit => fit::program(p, args, threads),
        };
    }
    let Some(kind) = o.kind else {
        return Err(refuse(p, "must specify surface type --white or --pial"));
    };
    match &o.subject {
        None if o.input.is_none() => return Err(refuse(p, "no input surface set")),
        None if o.output.is_none() => return Err(refuse(p, "no output surface set")),
        Some(_) if o.input.is_some() => return Err(refuse(p, "cannot use both --i and --s")),
        Some(_) if o.output.is_some() => return Err(refuse(p, "cannot use both --o and --s")),
        Some(_) => of_subject(p, &mut o)?,
        None => o.still_parcellation = o.parcellation.clone(),
    }
    if o.darkest {
        // (the volume as it is read)
        o.white_matter = None;
    }
    let o = o;
    let (Some(input), Some(output)) = (&o.input, &o.output) else {
        return Err(Stop::Exit(1));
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
    let mut cover = None;
    if let Some(name) = &o.cover {
        // (no new line after it: observed)
        p.put_out(&[b"Reading in ", &name[..]].concat());
        cover = Some(needed(p.mri_read_whole(name)?)?);
    }
    if o.ventricles.is_some() && o.segmentation.is_none() {
        return Err(refuse(p, "--fill-lat-vents requires a segmentation"));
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
    let threads = o.threads(p);
    // (one team of threads for all of it: there are many short loops)
    team(threads, || {
        let volumes = [&o.volume, &o.segmentation, &o.white_matter];
        let early = Early::new(p, volumes.into_iter().flatten(), o.still_surface.as_ref());
        beside(early.work(), || {
            placed(
                p,
                &o,
                kind,
                (input, output),
                &early,
                cover,
                threads,
                started,
            )
        })
    })
}

/// The placement of a surface, its options checked.
#[allow(clippy::too_many_arguments)]
fn placed(
    p: &mut Process,
    o: &Options,
    kind: Kind,
    (input, output): (&[u8], &[u8]),
    early: &Early,
    cover: Option<Mri>,
    threads: usize,
    started: Instant,
) -> Result<i32, Stop> {
    let stats = if o.stats.read {
        o.stats
    } else {
        detected(p, o, threads)?
    };
    let Some(volume) = &o.volume else {
        p.note(
            &FS_1559,
            "a placement without a volume (FreeSurfer crashes)",
        );
        return Err(crash(p, "no input volume set"));
    };
    if let Some(name) = &o.stats_out
        && std::fs::write(path_of(name), stats.written()).is_err()
    {
        // (FreeSurfer ends too, and says nothing: observed)
        if !p.mode().reproduce() {
            p.note(&FS_1558, "said (FreeSurfer ends without a word)");
            say(p, &[b"ERROR: writing to ", name]);
        }
        return Err(Stop::Exit(1));
    }

    say(p, &[b"Reading in input surface ", input]);
    let mut surface = needed(read::mris_read(p, input, true)?)?;
    let mut stood = None;
    let mut s = if surface.ripped.is_some() || surface.mesh.faces().is_empty() {
        // (FreeSurfer's own way: it ends here for a surface nobody has a neighbour in)
        let mut s = Shape::measured(p, &surface, threads)?;
        s.set_hops(p, 2)?;
        s
    } else {
        // (the same without the third ring and the distances, which nothing here asks for)
        let mut s = Shape::with_neighbours(&surface, 2, threads);
        measure_whole(p, &mut s, &mut stood)?;
        s.reset_hops(p, 2)?;
        s
    };
    measure_whole(p, &mut s, &mut stood)?;
    if let Some((of, name)) = &o.blend {
        let theirs = needed(positions_of(p, &surface, name)?)?;
        let (of, rest) = (*of as f32, (1.0 - *of) as f32);
        for (own, theirs) in s.at.iter_mut().flatten().zip(theirs.iter().flatten()) {
            *own = of * theirs + rest * *own;
        }
        measure_whole(p, &mut s, &mut stood)?;
    }
    if o.smooth > 0 {
        if !o.smooth_late {
            let n = o.smooth;
            p.put_out(format!("Smoothing surface before ripping with {n} iterations\n").as_bytes());
            s.average_positions(n);
        }
    } else {
        p.put_out(b"Not smoothing input surface\n");
    }
    measure_whole(p, &mut s, &mut stood)?;
    let marked = s.remove_crossings(p);
    let before = s.at.clone();
    measure_whole(p, &mut s, &mut stood)?;
    // T:surface
    // (what the steps need of the surface as it lies in space is made beside the lines about it)
    let (skin, layout) = (OnceLock::new(), OnceLock::new());
    let make_skin = || Patches::new(&s.mesh, &s.at, threads);
    let make_layout = || moves::Layout::new(&s);
    let aside: Vec<Box<dyn FnOnce() + Send + '_>> = vec![
        Box::new(|| {
            skin.get_or_init(make_skin);
        }),
        Box::new(|| {
            layout.get_or_init(make_layout);
        }),
    ];
    beside(aside, || quality::tell(p, &s, &before));
    skin.get_or_init(make_skin);
    layout.get_or_init(make_layout);
    let (skin, layout) = (skin.into_inner().flatten(), layout.into_inner());
    if s.at != before {
        // (each of the four lines measures the surface anew: a neighbour of a vertex that was pushed away has its new normal then)
        for _ in 0..3 {
            measure_whole(p, &mut s, &mut stood)?;
        }
    }
    drop(before);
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
            needed(positions_of(p, &surface, name)?).map(Some)
        }
    };
    let white = beside(p, &o.white_surface, "white")?;
    let repelling = beside(p, &o.other_surface, "repulsion")?;
    let mut regions = None;
    if let Some(name) = &o.parcellation {
        say(p, &[b"Reading in aparc ", name]);
        regions = Some(Annotation::read(p, name, &surface)?);
    } else {
        p.put_out(b"Not reading in aparc\n");
    }
    say(p, &[b"Reading in input volume ", volume]);
    // T:v-before
    let mut brain = needed(early.volume(p, volume)?)?;
    // T:v-read
    let mut labels = None;
    let segmentation = match &o.segmentation {
        None => None,
        Some(name) => {
            say(p, &[b"Reading in seg volume ", name]);
            let m = needed(early.volume(p, name)?)?;
            // T:v-read
            let way = Way::new(p, &surface.geometry, &m)?;
            // (a target is looked for so far, and 1 mm further)
            let smallest = m.geom.xsize.min(m.geom.ysize).min(m.geom.zsize);
            let reach = (2.0 * o.farthest + 1.0) / f64::from(smallest);
            let side = o.side.unwrap_or_else(|| surface.hemisphere.code());
            let grid = Grid::new(p, &m, |v| v)?;
            let kept = o.ventricles.is_some() || o.second.is_some() || o.refine.is_some();
            labels = kept.then_some(m);
            Some(Segmentation::new(grid, way, side, reach))
        }
    };
    // T:v-seg
    let way = Way::new(p, &surface.geometry, &brain)?;
    let (voxel, smallest) = {
        let g = &brain.geom;
        (g.xsize, g.xsize.min(g.ysize).min(g.zsize))
    };
    let across = across(&surface.geometry);
    let mut wm = None;
    if let Some(name) = &o.white_matter {
        say(p, &[b"Reading in wm volume ", name]);
        wm = Some(needed(early.volume(p, name)?)?);
    }
    let beside = o.second.is_some() || o.refine.is_some();
    // (without a volume of the white matter nothing is prepared, and nothing written: observed)
    let asked = prepare::Asked {
        kind,
        stats: &stats,
        options: o,
        segmentation: labels.as_ref(),
        whole: beside || (o.midline && kind == Kind::Pial),
    };
    let mut whole = None;
    let volumes = match (&mut wm, &o.volume_out) {
        (Some(wm), None) if !asked.whole => prepare::prepare(p, &mut brain, wm, &asked)?,
        (Some(wm), out) => {
            let made = prepare::by_steps(p, &mut brain, wm, &asked, out.as_deref())?;
            whole = made.whole;
            if o.volume_only {
                p.put_out(b"output volume only requested so exiting now\n");
                return Ok(0);
            }
            Volumes::new(p, &brain, made.targets.as_ref())?
        }
        (None, out) => {
            if out.is_some() || o.ventricles.is_some() {
                if !p.mode().reproduce() {
                    p.note(&FS_1556, "refused (FreeSurfer passes over them)");
                    return Err(refuse(
                        p,
                        "--outvol, --outvol-only and --fill-lat-vents need --wm",
                    ));
                }
                p.note(&FS_1556, "passed over");
            }
            Volumes::new(p, &brain, None)?
        }
    };
    // (a volume that was not made ready holds no marks)
    let whole = whole.or_else(|| beside.then(|| brain.clone()));
    drop((brain, wm));

    // T:volumes
    // the vertices that stay
    let side = o.side.unwrap_or_else(|| surface.hemisphere.code());
    let mut run = Placement {
        o,
        kind,
        side,
        stats: &stats,
        targets: vec![Target::NONE; s.vertices()],
        refused: vec![false; s.vertices()],
        made: vec![[0.0; 4]; s.vertices()],
        freeze: Freeze::new(o, early, kind, side, regions, marked),
        second: None,
        refine: None,
        points: None,
        cover,
        low: None,
        left: Vec::new(),
        stood,
        skin,
        layout,
        geometry: surface.geometry.clone(),
        segmentation,
        white: white.unwrap_or_else(|| s.at.clone()),
        other: repelling.clone().unwrap_or_else(|| s.at.clone()),
        way,
        voxel,
        smallest: smallest.into(),
        across,
    };
    match (&volumes, &whole) {
        // (the midline of a pial surface: the volume `--outvol` writes, with the bright voxels as they were: observed)
        (_, Some(m)) if o.midline && kind == Kind::Pial => {
            let unmarked = Grid::new(p, m, |v| v)?;
            run.hold(p, &mut s, &unmarked)?;
        }
        (Volumes::Bytes(v), _) => run.hold(p, &mut s, &v.first)?,
        (Volumes::Numbers(v), _) => run.hold(p, &mut s, &v.first)?,
    }
    let begun = s.at.clone();
    if o.smooth_late && o.smooth > 0 {
        let n = o.smooth;
        p.put_out(format!("Smoothing surface after ripping with {n} iterations\n").as_bytes());
        s.average_positions(n);
        // (the normals stay those of before: observed)
    }

    // T:still
    let refined = o.refine.as_ref().and(whole.clone());
    if let Some((name, contrast)) = &o.second {
        say(p, &[b"Reading in multimodal volume ", name]);
        let volume = needed(p.mri_read_whole(name)?)?;
        p.put_out(b"Using multi modal weights \n");
        if o.weights.intensity.is_some_and(|w| w > 0.0) {
            p.note(&FS_2195, "one volume pulled towards the other's values");
        }
        if let Some(brain) = whole {
            let (labels, g) = (labels.as_ref(), &surface.geometry);
            run.second = Some(Second::new(
                p, *contrast, o.range, volume, labels, &brain, &begun, g,
            )?);
        }
    }
    if o.is_modal() && o.second.is_none() {
        p.put_out(b"Using multi modal weights \n");
    }
    if let (Some(given), Some(brain)) = (&o.refine, &refined) {
        let labels = labels.as_ref();
        let second = o.second.as_ref().map(|(_, c)| *c as i32);
        run.refine = Some(Refine::new(
            p,
            given,
            o.least_gray,
            second,
            brain,
            labels,
            &surface,
            output,
        )?);
        // (it is asked in place of a single second volume)
        run.second = None;
    }
    drop((labels, refined));
    if let Some(wanted) = o.points.clone() {
        run.points = Some(Points::new(
            p,
            wanted,
            &surface.geometry,
            o.points_out.told,
        )?);
    }
    let terms = run.terms(p);
    p.put_out(
        format!(
            "opt weights int={} loc={} rep={} nspr={} curv={}\n",
            text("%g", terms.intensity.into()),
            text("%g", terms.location.into()),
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
            of((kind == Kind::Pial).then_some(&begun[..])),
            s.vertices()
        )
        .as_bytes(),
    );
    if let Some((name, factor)) = &o.myelin {
        say(p, &[b"CBVO High Myelin\nCBVO Reading label ", name]);
        let label = needed(read_label(p, name, false)?)?;
        let n = s.vertices();
        let points = label.points().iter().filter(|q| q.deleted == 0);
        if points.map(|q| q.vno).any(|v| v < 0 || v as usize >= n) {
            p.note(
                &FS_1479,
                "the label's vertices that the surface does not have left out",
            );
        }
        let low = stats.between(*factor);
        p.put_out(
            format!(
                "CBVO Creating mask {n}\nAltBorderLowFactor = {}, AltBorderLow = {}\n",
                text("%g", *factor),
                text("%g", low)
            )
            .as_bytes(),
        );
        run.low = Some((within(&label, n), low));
    }
    match &volumes {
        Volumes::Bytes(v) => run.place(p, &mut s, v, &terms),
        Volumes::Numbers(v) => run.place(p, &mut s, v, &terms),
    }?;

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
    let flags = |of: &dyn Fn(usize) -> bool| (0..s.vertices()).map(of).collect::<Vec<bool>>();
    let mut failed = false;
    if let Some(name) = &o.still_out {
        say(p, &[b"Writing ripflagout to ", name]);
        failed |= write_flags(p, &flags(&|v| s.is_ripped(v)), types::FLOAT, name)? != 0;
    }
    if let Some(name) = &o.peaks_out {
        say(p, &[b"Writing LocalMaxFoundFlag to ", name]);
        failed |= write_flags(p, &flags(&|v| run.targets[v].peak), types::INT, name)? != 0;
    }
    if let Some(name) = &o.targets_out {
        say(p, &[b"writing surface targets to ", name]);
        surface.position = Columns::from_triples(run.targets.iter().map(|t| t.at));
        failed |= write::mris_write(p, &surface, name)? != 0;
    }
    if let Some(points) = &run.points {
        failed |= points.write(p, &s, &surface.geometry, &o.points_out)?;
    }
    failed |= run.refine.as_ref().is_some_and(|r| r.failed);
    let peak = p.vm_peak();
    p.put_out(
        format!("#VMPC# mris_place_surfaces VmPeak  {peak}\nmris_place_surface done\n").as_bytes(),
    );
    if failed {
        let how = if p.mode().reproduce() {
            "status 0"
        } else {
            "status 1"
        };
        p.note(&FS_1558, how);
    }
    Ok(i32::from(failed && !p.mode().reproduce()))
}

/// A number per vertex as a volume of one row, by the volumes' own writer.
fn write_flags(p: &mut Process, flags: &[bool], kind: i32, name: &[u8]) -> Result<i32, Stop> {
    let mut m = p.mri_alloc(flags.len() as i32, 1, 1, kind, 1, true)?;
    let number = |f: &bool| match kind {
        types::INT => i32::from(*f).to_le_bytes(),
        _ => f32::from(u8::from(*f)).to_le_bytes(),
    };
    m.voxels = Some(flags.iter().flat_map(number).collect());
    p.mri_write(&mut m, name, 0)
}

/// The positions of a surface's file, one that has the placed surface's faces; `None` after a message.
fn positions_of(
    p: &mut Process,
    surface: &Surface,
    name: &[u8],
) -> Result<Option<Vec<Four>>, Stop> {
    let mut other = surface.clone();
    let status = positions::read_vertex_positions(p, &mut other, name)?;
    Ok((status == 0).then(|| fours(&other.position)))
}

/// A label by its name (`specs/freesurfer-io.md` §77), as the first to write on standard error reads it: the C library's `perror` then
/// leaves its own `errno`, which the message after it shows (`specs/mri_convert.md` §4.10). `subject`: its folder is asked for, for a
/// name without one.
pub(crate) fn read_label(
    p: &mut Process,
    name: &[u8],
    subject: bool,
) -> Result<Option<Label>, Stop> {
    const INVALID: i32 = 22;
    let subject = subject.then_some(&b""[..]);
    let mark = (0..name.len()).find(|&i| name[i..].starts_with(b".label"));
    let mut file = name.to_vec();
    if mark.is_none() {
        file.extend_from_slice(b".label");
    }
    if subject.is_some() && !has_folder(name) {
        let Some(folder) = p.env.get("SUBJECTS_DIR") else {
            return p.label_read(subject, name);
        };
        let stem = &name[..mark.unwrap_or(name.len())];
        file = [folder, b"//label/", stem, b".label"].concat();
    }
    if file_exists(&file) || file_exists(name) {
        return p.label_read(subject, name);
    }
    let why = std::fs::File::open(path_of(&file)).err();
    let why = why.and_then(|e| e.raw_os_error()).unwrap_or(2);
    p.put_err(format!("{}\n", strerror(why)).as_bytes());
    p.errno = INVALID;
    let text = [&p.progname[..], b": could not open label file ", &file].concat();
    p.error_printf(codes::NO_FILE, &text);
    Ok(None)
}

/// The names of a subject's files, those given by themselves too (`--s`: `specs/mris_place_surface.md` §1).
fn of_subject(p: &mut Process, o: &mut Options) -> Result<(), Stop> {
    let Some(words) = &o.subject else {
        return Ok(());
    };
    let [subject, input, output] = [&words[0], &words[2], &words[3]];
    let side = o.side_name.clone().unwrap_or_default();
    let folder = p.env.get("SUBJECTS_DIR").unwrap_or(b"(null)").to_vec();
    let path = |p: &mut Process, parts: &[&[u8]]| {
        let path = [&folder[..], b"/", subject, b"/", &parts.concat()].concat();
        if path.len() >= PATH_ROOM {
            if p.mode().reproduce() {
                p.note(&FS_1560, "FreeSurfer's abort");
                p.put_err(b"*** buffer overflow detected ***: terminated\n");
                return Err(Stop::Exit(ABORTED));
            }
            p.note(&FS_1560, "the whole name taken");
        }
        Ok(Some(path))
    };
    let finished = matches!(&input[..], b"white" | b"white.preaparc");
    let regions = finished || o.with_regions || o.parcellation.is_some();
    let made = [
        path(p, &[b"mri/", &o.names[1]])?,
        path(p, &[b"mri/wm.mgz"])?,
        path(p, &[b"mri/", &o.names[0]])?,
        path(p, &[b"label/", &side, b".aparc.annot"])?.filter(|_| regions),
    ];
    o.input = path(p, &[b"surf/", &side, b".", input])?;
    o.output = path(p, &[b"surf/", &side, b".", output])?;
    if &input[..] != b"orig" {
        o.smooth = 0;
    }
    // (FreeSurfer reads for that surface the name given with --aparc, and nothing where none was)
    o.still_parcellation = match &o.parcellation {
        Some(name) => Some(name.clone()),
        None if p.mode().reproduce() => None,
        None => made[3].clone(),
    };
    if o.still_surface.is_some() && o.still_parcellation.is_none() && regions {
        p.note(&FS_2258, "the surface of --rip-surf without a parcellation");
    }
    let mut lost = false;
    let given = [
        &mut o.volume,
        &mut o.white_matter,
        &mut o.segmentation,
        &mut o.parcellation,
    ];
    for (name, made) in given.into_iter().zip(made) {
        lost |= name.is_some() && *name != made;
        if name.is_none() || p.mode().reproduce() {
            *name = made;
        }
    }
    if lost {
        let how = if p.mode().reproduce() {
            "the subject's own in their place"
        } else {
            "the files given are used"
        };
        p.note(&FS_2258, how);
    }
    Ok(())
}

/// The intensities' statistics of the subject (`specs/freesurfer-mris-place-surface.md` §15.6).
fn detected(p: &mut Process, o: &Options, threads: usize) -> Result<Stats, Stop> {
    let subject = o.subject.as_ref().map_or(&b"(null)"[..], |w| &w[0]);
    let folder = p.env.get("SUBJECTS_DIR").unwrap_or(b"(null)").to_vec();
    let side = o.side_name.clone().unwrap_or(b"(null)".to_vec());
    let path = |parts: &[&[u8]]| [&folder[..], b"/", subject, b"/", &parts.concat()].concat();
    let mut t1 = needed(p.mri_read_whole(&path(&[b"mri/brain.finalsurfs.mgz"]))?)?;
    let mut wm = needed(p.mri_read_whole(&path(&[b"mri/wm.mgz"]))?)?;
    let surface = needed(read::mris_read(
        p,
        &path(&[b"surf/", &side, b".orig"]),
        true,
    )?)?;
    let code = o.side.map_or(-1, |s| s + 1);
    let mut stats = detect(
        p,
        &mut t1,
        &mut wm,
        &Sides::One(&surface, code),
        &Given::default(),
        threads,
    )?;
    if !o.limits_given.is_empty() {
        if p.mode().reproduce() {
            p.note(&FS_2255, "the limits given are lost");
        } else {
            p.note(&FS_2255, "the limits given are kept");
            for &(k, v) in &o.limits_given {
                stats.numbers[k] = v;
            }
        }
    }
    Ok(stats)
}

/// The three voxel sizes of the volume a surface's file names, together, mm.
fn across(g: &VolGeom) -> f64 {
    if g.valid == 0 {
        return 3.0;
    }
    f64::from((g.xsize + g.ysize) + g.zsize)
}

/// The end of a call at which FreeSurfer's program crashes: its status, or an error's by default.
fn crash(p: &mut Process, what: &str) -> Stop {
    if p.mode().reproduce() {
        Stop::Exit(SEGMENTATION_FAULT)
    } else {
        refuse(p, what)
    }
}

/// What a scale's search for the borders is given beside the image.
struct Look<'a> {
    limits: stats::Limits,
    sigma: f64,
    stop: Option<&'a (Grid<f32>, Way)>,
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
    /// The last step each vertex made.
    made: Vec<Four>,
    freeze: Freeze<'a>,
    second: Option<Second>,
    refine: Option<Refine>,
    points: Option<Points>,
    /// The segmentation the surface shall lie around.
    cover: Option<Mri>,
    /// The vertices whose lowest border intensity is another, and that one.
    low: Option<(Vec<bool>, f64)>,
    /// What the searches leave of the intensities along the last vertices' lines (FS-1552).
    left: Vec<f32>,
    /// Where the vertices stood when the surface was last measured.
    stood: Stood,
    /// What the steps are made with, from before the first.
    skin: Option<Patches>,
    layout: Option<moves::Layout>,
    /// The geometry of the volume the surface was made from.
    geometry: VolGeom,
    segmentation: Option<Segmentation>,
    white: Vec<Four>,
    /// The surface the targets lie near, and the pial one is pushed away from.
    other: Vec<Four>,
    way: Way,
    voxel: f32,
    smallest: f64,
    /// The voxels' mean size, mm.
    across: f64,
}

impl Placement<'_> {
    /// The weights: a surface's kind decides the repulsions that were not given (FS-1866: FreeSurfer's some of those that were).
    fn terms(&self, p: &mut Process) -> Terms {
        let w = &self.o.weights;
        let white = self.kind == Kind::White;
        let springs = if self.o.mild_springs {
            (0.3, 0.3)
        } else {
            (1.0, 0.5)
        };
        // (what is not given is another with a second volume)
        let (own, usual) = match self.o.is_modal() {
            true if white => ((0.025, 0.0), (0.0, 0.5, 0.5, 1.0)),
            true => ((0.025, 5.0), (0.0, 0.5, 0.5, 1.0)),
            false if white => ((5.0, 0.0), (0.2, 0.0, 1.0, springs.1)),
            false => ((0.0, 5.0), (0.2, 0.0, 1.0, springs.1)),
        };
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
            intensity: w.intensity.unwrap_or(usual.0),
            location: w.location.unwrap_or(usual.1),
            curvature: w.curvature.unwrap_or(usual.2),
            spring: w.spring.unwrap_or(0.0),
            stretch: w.stretch.unwrap_or(0.0),
            hinge: w.hinge.unwrap_or(0.0),
            tangential_spring: w.tangential_spring.unwrap_or(springs.0),
            normal_spring: w.normal_spring.unwrap_or(usual.3),
            repulsion: given.0,
            other_repulsion: given.1,
            longest: self.o.longest,
        }
    }

    /// Finds the vertices that keep their places.
    fn hold<T: Voxel>(
        &mut self,
        p: &mut Process,
        s: &mut Shape,
        volume: &Grid<T>,
    ) -> Result<(), Stop> {
        let seg = self.segmentation.as_ref();
        self.freeze
            .run(p, s, seg, (volume, &self.way), &mut self.targets)
    }

    /// The targets of one scale at the borders of an image: the volume, the one its slopes are taken of, the way to them, how steep it is.
    fn border<T: Voxel>(
        &mut self,
        p: &mut Process,
        s: &Shape,
        (volume, slopes, way, steepest): (&Grid<T>, &Grid<T>, &Way, f64),
        look: &Look,
    ) {
        p.put_out(b"Computing target border values \n");
        let began = Instant::now();
        let image = Image {
            stop: look.stop,
            sign: if self.o.turned { -1.0 } else { 1.0 },
            volume,
            slopes,
            way,
            segmentation: self.segmentation.as_ref(),
            voxel: self.voxel,
            steepest,
        };
        let rules = Rules {
            kind: self.kind,
            limits: look.limits,
            sigma: look.sigma,
            farthest: 2.0 * self.o.farthest,
            side: self.side,
            first_peak: self.o.first_peak,
            watched: self.o.watched,
        };
        let low = self.low.as_ref().map(|(of, v)| (&of[..], *v));
        let (other, left) = (&self.other, &mut self.left);
        targets::find(p, s, other, &image, &rules, low, left, &mut self.targets);
        p.put_out(
            format!(
                "MRIScomputeBorderValues_new() finished in {} min\n\n\n",
                text("%6.4f", began.elapsed().as_secs_f64() / 60.0)
            )
            .as_bytes(),
        );
        // (not without a segmentation: observed)
        if self.kind == Kind::White && self.segmentation.is_some() {
            targets::tell_expansion(p, s, &self.targets);
        }
        p.put_out(b"Averaging target values for 5 iterations...\n");
        targets::average(s, &mut self.targets, 5);
    }

    /// The four scales.
    fn place<T: Voxel>(
        &mut self,
        p: &mut Process,
        s: &mut Shape,
        volumes: &Prepared<T>,
        terms: &Terms,
    ) -> Result<(), Stop> {
        // (0 is none given: observed)
        let mut averages = self
            .o
            .averages
            .filter(|n| *n != 0)
            .unwrap_or(match self.kind {
                Kind::White => 4,
                Kind::Pial if self.o.is_modal() => 4,
                Kind::Pial => 16,
            });
        // (a spring is never stronger than 1; a white surface's tangential one may be: observed)
        let mut terms = *terms;
        terms.normal_spring = terms.normal_spring.min(1.0);
        terms.spring = terms.spring.min(1.0);
        if self.kind == Kind::Pial {
            terms.tangential_spring = terms.tangential_spring.min(1.0);
        }
        let terms = &terms;
        p.put_out(format!("n_averages {averages}\n").as_bytes());
        // (the slopes are taken of the volume with 0 for 255, when it is one of bytes: the same one where there is none)
        let first = &volumes.first;
        let bright = |v: T| T::BYTES && v.number() == 255.0;
        const SOME: usize = 1 << 18;
        let mut is_there = vec![false; first.voxels.len().div_ceil(SOME)];
        each(s.threads, pieces(&mut is_there, 1), |(k, to)| {
            let some = first.voxels[k * SOME..].chunks(64).take(SOME / 64);
            to[0] = some.fold(false, |a, v| {
                a | v.iter().fold(false, |a, &v| a | bright(v))
            });
        });
        let without = is_there.contains(&true).then(|| {
            let mut voxels = first.voxels.clone();
            each(s.threads, pieces(&mut voxels, SOME), |(_, some)| {
                for v in some {
                    *v = if bright(*v) { T::of(0.0) } else { *v };
                }
            });
            Grid {
                outside: 0.0,
                size: first.size,
                voxels,
            }
        });
        let slopes = without.as_ref().unwrap_or(first);
        let steepest = {
            let most = |g| profile::steepest(g, s.threads);
            without
                .as_ref()
                .map_or(most(first), |w| most(first).max(most(w)))
        };
        let field = Field {
            volume: volumes.second.as_ref().unwrap_or(&volumes.first),
            way: &{ self.way },
            voxel: self.smallest,
            across: self.across,
            bounded: p.mode().reproduce(),
        };
        let other = (terms.other_repulsion > 0.0).then(|| Other {
            normal: pull::normals(s, &self.other),
            at: self.other.clone(),
        });
        let limits = match self.kind {
            Kind::White => self
                .stats
                .white(p, self.o.border_factor, self.o.border_low_given),
            Kind::Pial => self.stats.pial(),
        };
        // (the resting length asks for the surface's measures: the normals are those of a surface smoothed late, observed)
        if terms.stretch > 0.0 {
            measure_whole(p, s, &mut self.stood)?;
        }
        let edges = if terms.stretch > 0.0 || terms.hinge > 0.0 {
            let edges = Edges::new(s);
            let mut long = edges.resting_length(s);
            if long.is_none() && terms.stretch > 0.0 {
                p.note(
                    &FS_2252,
                    "the mean length of all edges (FreeSurfer crashes)",
                );
                if p.mode().reproduce() {
                    return Err(Stop::Exit(SEGMENTATION_FAULT));
                }
                long = edges.usual_length(s);
            }
            Some((edges, long.unwrap_or(0.0)))
        } else {
            None
        };
        let stop = match &self.o.stop {
            Some(m) => Some((Grid::new(p, m, |v| v)?, Way::new(p, &self.geometry, m)?)),
            None => None,
        };
        // T:p-before
        let mut held = position::Held {
            skin: self.skin.take(),
            layout: self.layout.take().unwrap_or_default(),
            stood: self.stood.take(),
        };
        // T:p-skin
        let mut sigma = FIRST_SIGMA;
        let mut steps = 0;
        // (the pial surface's targets are never without an average)
        let least = match self.kind {
            Kind::White => 0,
            Kind::Pial => 2,
        };
        let mut number = 0;
        let mut covered: Option<(Grid<f32>, Way)> = None;
        let mut below = None;
        while averages >= least {
            p.put_out(
                format!(
                    "Iteration {number} =========================================\nn_averages={averages}, current_sigma={}\n",
                    text("%g", sigma)
                )
                .as_bytes(),
            );
            if number == 1 && self.o.shrink >= 0.0 {
                // (before its midline)
                shrink::shrink(p, s, self.o.shrink)?;
                held.stood = None;
            }
            if self.freeze.is_repeated() {
                p.put_out(b"Freezing midline and others\n");
                self.hold(p, s, &volumes.first)?;
            }
            if let (0, Some(labels)) = (number, &self.cover) {
                covered = Some(cover::around(
                    p,
                    labels,
                    self.side,
                    self.kind,
                    &self.geometry,
                )?);
                // (the slopes are taken where the volume ends at 0)
                below = covered.as_ref().map(|(map, _)| Grid {
                    outside: 0.0,
                    ..map.clone()
                });
                for (v, t) in self.targets.iter_mut().enumerate() {
                    if !s.is_ripped(v) {
                        t.value = 0.0;
                    }
                }
            }
            if let Some(refine) = &mut self.refine {
                let (at, targets) = (&self.white, &mut self.targets);
                refine.find(p, s, at, targets)?;
            } else if let Some(second) = &mut self.second {
                let voxel = self.voxel.into();
                let (at, targets) = (&self.white, &mut self.targets);
                second.find(p, s, at, self.side, &self.geometry, voxel, targets)?;
                // (it leaves the measures of a smoothed surface)
                held.stood = None;
            } else if self.o.darkest {
                cover::darkest(p, s, first, &self.way, self.voxel, &mut self.targets);
            } else {
                // T:hold
                let look = Look {
                    limits,
                    sigma,
                    stop: stop.as_ref(),
                };
                match &covered {
                    // (a volume of distances: its numbers are never of a lattice)
                    Some((map, way)) => {
                        let image = (map, below.as_ref().unwrap_or(map), way, f64::INFINITY);
                        self.border(p, s, image, &look);
                    }
                    None => {
                        self.border(p, s, (first, slopes, &{ self.way }, steepest), &look);
                    }
                }
            }
            // T:targets
            let g = |w: f32| text("%g", w.into());
            p.put_out(
                format!(
                    "Positioning Surface: tspring = {}, nspring = {}, spring = {}, niters = 100 l_repulse = {}, l_surf_repulse = {}, checktol = {}\n",
                    g(terms.tangential_spring),
                    g(terms.normal_spring),
                    g(terms.spring),
                    g(terms.repulsion),
                    g(terms.other_repulsion),
                    i32::from(self.o.is_modal())
                )
                .as_bytes(),
            );
            // (FreeSurfer has let go of the volume the surface moves in, but for a pial surface and a volume made ready)
            let kept = self.kind == Kind::Pial && self.o.white_matter.is_some();
            if number == 0 && self.cover.is_some() && !kept {
                let how = if p.mode().reproduce() {
                    "status 139 (FreeSurfer first prints its positioning's settings, from the memory let go of)"
                } else {
                    "the volume kept"
                };
                p.note(&FS_1865, how);
                if p.mode().reproduce() {
                    return Err(Stop::Exit(SEGMENTATION_FAULT));
                }
            }
            for time in 0..self.o.times {
                p.put_out(format!("\n\nPositioning surface subiter {time}\n").as_bytes());
                position::position(
                    p,
                    s,
                    &field,
                    terms,
                    &self.targets,
                    Scale {
                        sigma,
                        averages,
                        steps: STEPS,
                        first: number == 0 && time == 0,
                        shorten: self.o.is_modal(),
                    },
                    other.as_ref(),
                    edges.as_ref(),
                    &mut self.refused,
                    &mut self.made,
                    self.side,
                    &mut steps,
                    &mut held,
                    self.points.as_mut().filter(|q| q.is_on()),
                )?;
                p.put_out(b"  done positioning surface\n");
            }
            // (the counts of the next scale's lines see a vertex that has become still at no distance: §8.2)
            for t in &mut self.targets {
                t.distance = 0.0;
            }
            self.freeze.marked.clear();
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
