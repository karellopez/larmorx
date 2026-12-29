// SPDX-License-Identifier: Apache-2.0
//! The program (`specs/freesurfer-mri-em-register.md` §1 to §5): the command line, the files, the
//! atlas's model, the search, the alignments, and the messages in their order.

use std::io::Write;
use std::time::Instant;

use larmorx_core::defects::{
    FS_335, FS_337, FS_1374, FS_1380, FS_1383, FS_1387, FS_1394, FS_1444, FS_1488, UpstreamDefects,
};
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::mri::lta::{Lta, lta_type};
use larmorx_fs_core::mri::types;
use larmorx_fs_core::mri::volume::Mri;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::volume::ltawrite::{FileOutputs, TransformOutputs};
use larmorx_fs_core::volume::{Dst, VolOut};
use larmorx_fs_core::{Environment, Process, Stop};

use super::affine;
use super::align::{Aligned, Alignment, Classes, Several};
use super::cli::{self, Parsed, Rows, Settings, f};
use super::criteria::{Criterion, Gaussians, Judge};
use super::criterion::{Grid, Single};
use super::files::{self, Placed};
use super::help::HELP;
use super::samples::{self, Samples, Thinning};
use super::search::{EveryCandidate, Finder, Ranges, Search, halved};
use super::snapshots::Snapshots;
use super::{change, exvivo, flash, intensity, model};
use crate::gca::Atlas;
use crate::mgh::Place;
use crate::model::{NO_LEFT, NO_RIGHT};
use crate::program::base_name;
use crate::renorm::{self, Order, Scales};

/// A run's options outside FreeSurfer's command line (larmorx's own).
#[derive(Clone, Debug)]
pub struct Options {
    pub mode: UpstreamDefects,
    /// The thread count (`None`: `-threads`, else `OMP_NUM_THREADS`, else the machine's).
    pub threads: Option<usize>,
    /// Where relative names start.
    pub place: Place,
}

pub(crate) fn line(p: &mut Process, text: impl AsRef<[u8]>) {
    p.put_out(text.as_ref());
    p.put_out(b"\n");
}

/// `<before><name><after>` and a new line.
pub(crate) fn named(p: &mut Process, before: &str, name: &[u8], after: &str) {
    p.put_out(before.as_bytes());
    p.put_out(name);
    p.put_out(after.as_bytes());
    p.put_out(b"\n");
}

/// A diagnostic (`LARMORX_EMREG_TIMES`): the time since the last mark, on standard error.
pub(super) struct Marks(Option<Instant>);

impl Marks {
    pub(super) fn new() -> Marks {
        Marks(crate::diag::switch("LARMORX_EMREG_TIMES").map(|_| Instant::now()))
    }

    pub(super) fn mark(&mut self, what: &str) {
        if let Some(since) = &mut self.0 {
            eprintln!("TIME {:8.1} ms {what}", since.elapsed().as_secs_f64() * 1e3);
            *since = Instant::now();
        }
    }
}

/// A run that ends early: the exit status.
pub enum End {
    Status(i32),
    Stop(Stop),
}

/// Runs the program on `argv` (`argv[0]` the program's name) and returns its exit status.
pub fn run(
    argv: &[Vec<u8>],
    env: Environment,
    options: &Options,
    out: Box<dyn Write + Send>,
    err: Box<dyn Write + Send>,
) -> i32 {
    let mut p = Process::new(env, options.mode, out, err);
    p.progname = b"mri_em_register".to_vec();
    let status = whole(&mut p, argv, options);
    crate::told(&mut p);
    status
}

/// The whole program: its exit status.
fn whole(p: &mut Process, argv: &[Vec<u8>], options: &Options) -> i32 {
    let start = Instant::now();
    let from_env = p
        .env
        .get("OMP_NUM_THREADS")
        .and_then(|v| std::str::from_utf8(v).ok())
        .and_then(|v| v.trim().parse::<usize>().ok())
        .filter(|&n| n > 0);
    p.set_random_seed(-1);
    let (removed, left) = p.handle_version_option(argv, b"mri_em_register");
    if removed > 0 && left.len() <= 1 {
        p.flush();
        return 0;
    }
    let help = |p: &mut Process| {
        p.put_out(HELP.as_bytes());
        p.flush();
        1
    };
    let s = match cli::parse(p, &left, &options.place) {
        Parsed::Exit(status) => {
            p.flush();
            return status;
        }
        Parsed::Help => return help(p),
        Parsed::Done(s) => s,
    };
    if s.names.len() < 3 {
        return help(p);
    }
    if s.contrast && !p.mode().reproduce() {
        p.note(
            &FS_1383,
            "-contrast ends with an error (FreeSurfer says it is no longer supported, then crashes)",
        );
        p.flush();
        p.put_err(b"mri_em_register: -contrast is no longer supported\n");
        return 1;
    }
    let threads = options
        .threads
        .or(s
            .threads
            .and_then(|n| usize::try_from(n).ok())
            .filter(|&n| n > 0))
        .or(from_env)
        .unwrap_or_else(|| larmorx_core::parallel::resolve_threads(0));
    let status = larmorx_core::parallel::with_threads(threads, || {
        match register(p, &s, &options.place, threads, start) {
            Ok(status) | Err(End::Status(status)) => status,
            Err(End::Stop(stop)) => stop.status(),
        }
    });
    p.flush();
    status.unwrap_or(1)
}

/// Prints a C-style fatal error and gives its exit status.
pub(crate) fn fatal(p: &mut Process, code: i32, text: &[u8]) -> End {
    p.error_printf(code, text);
    p.flush();
    End::Status(larmorx_fs_core::messages::exit_status(code))
}

/// `mri_em_register: could not open <what> <name>.` and an empty line, status 255.
fn cannot_open(p: &mut Process, what: &str, name: &[u8]) -> End {
    let mut m = format!("mri_em_register: could not open {what} ").into_bytes();
    m.extend_from_slice(name);
    m.extend_from_slice(b".\n");
    fatal(p, codes::NO_FILE, &m)
}

/// Minutes and seconds as the program prints a time.
fn took(p: &mut Process, what: &str, from: Instant) {
    let seconds = from.elapsed().as_secs_f64().round() as u64;
    line(
        p,
        format!(
            "{what} took {} minutes and {} seconds.",
            seconds / 60,
            seconds % 60
        ),
    );
}

/// A transform with five decimals.
fn show(p: &mut Process, l: &Rows) {
    let m = matrix(l);
    p.matrix_print(Some(false), Some(&m), 5);
}

pub(crate) fn matrix(l: &Rows) -> Matrix {
    let mut m = Matrix::zeros(4, 4, MATRIX_REAL);
    for (r, row) in l.iter().enumerate() {
        for (c, &v) in row.iter().enumerate() {
            m.set(r as i32 + 1, c as i32 + 1, v);
        }
    }
    m
}

fn stars(p: &mut Process, n: usize) {
    line(p, "*".repeat(n));
}

/// A volume's file name from the call's folder.
pub(crate) fn file_name(name: &[u8], place: &Place) -> Vec<u8> {
    match place.0 {
        Some(_) => larmorx_fs_core::env::os_bytes(place.path(name).as_os_str()),
        None => name.to_vec(),
    }
}

/// The output written in the call's folder under the name as given, which its first line repeats.
struct Beside<'a>(&'a Place, FileOutputs);

impl TransformOutputs for Beside<'_> {
    fn create(&mut self, name: &[u8]) -> Result<(), i32> {
        self.1.create(&file_name(name, self.0))
    }

    fn write(&mut self, bytes: &[u8]) {
        self.1.write(bytes);
    }
}

/// Everything after the command line.
fn register(
    p: &mut Process,
    s: &Settings,
    place: &Place,
    threads: usize,
    start: Instant,
) -> Result<i32, End> {
    let mut marks = Marks::new();
    let n = s.names.len();
    let (inputs, atlas_name, out_name) = (&s.names[..n - 2], &s.names[n - 2], &s.names[n - 1]);
    line(
        p,
        format!("\n== Number of threads available to mri_em_register for OpenMP = {threads} == "),
    );
    line(p, format!("reading {} input volumes...", inputs.len()));
    let mut log_name = base_name(out_name);
    if log_name.len() >= 100 {
        p.note(
            &FS_1374,
            "an output whose name has 100 characters or more: the whole name",
        );
        if p.mode().reproduce() {
            p.flush();
            p.put_err(b"*** buffer overflow detected ***: terminated\n");
            return Err(End::Status(134));
        }
    }
    log_name.extend_from_slice(b".log");
    named(p, "logging results to ", &log_name, "");
    // the atlas (§3.3) and its model (§4.2)
    named(p, "reading '", atlas_name, "'...");
    let since = Instant::now();
    let read = if s.exvivo {
        Atlas::read_with_neighbours(atlas_name, place)
    } else {
        Atlas::read(atlas_name, place)
    };
    for t in read.iter().flat_map(|a| &a.said) {
        line(p, t);
    }
    took(p, "GCAread", since);
    marks.mark("the atlas read");
    let mut atlas = match read {
        Ok(a) => a,
        Err(e) => {
            p.errno = e.errno;
            p.error_printf(codes::BAD_FILE, &e.message);
            return Err(cannot_open(p, "GCA", atlas_name));
        }
    };
    let mut clamp = s.clamp.unwrap_or(6.0);
    if atlas.ninputs > 1 && s.clamp.is_none() {
        line(p, "disabling robust clamp for multispectral data");
        clamp = 2000.0;
    }
    if s.baby {
        change::rescale(p, &mut atlas, change::FLUID, (240.0f64 / 190.0) as f32)?;
    }
    if s.exvivo {
        change::rescale(p, &mut atlas, change::GRAY, (180.0f64 / 140.0) as f32)?;
    }
    if s.no_right {
        crate::model::remove_hemisphere(&mut atlas, &crate::model::RIGHT_LABELS, NO_RIGHT);
    }
    if s.no_left {
        crate::model::remove_hemisphere(&mut atlas, &crate::model::LEFT_LABELS, NO_LEFT);
    }
    if s.no_cerebellum {
        crate::model::remove_cerebellum(&mut atlas);
    }
    if s.novar {
        for t in crate::model::regularize_covariances(&mut atlas, 1.0) {
            line(p, t);
        }
    }
    for t in model::repair_variances(&mut atlas) {
        line(p, t);
    }
    if !s.label_scales.is_empty() || s.shown.voxel.is_some() {
        // (without -lscale every scale is 0: nothing changes, but -debug_voxel's node is told of)
        let scales = if s.label_scales.is_empty() {
            Scales::none()
        } else {
            Scales::of_labels(&s.label_scales)
        };
        for t in renorm::apply_scales_telling(&mut atlas, &scales, Order::Priors, s.shown.voxel) {
            line(p, t);
        }
    }
    if let Some(name) = &s.renorm {
        change::renorm_file(p, &mut atlas, name, "...", place)?;
    }
    marks.mark("the variances");
    let (mut input, sequences) = read_inputs(p, s, inputs, place)?;
    atlas = to_the_inputs(p, s, atlas, &mut input, &sequences)?;
    if atlas.ninputs != inputs.len() {
        p.errno = 0;
        let t = format!(
            "mri_em_register: must specify {} input volumes, not {} for this atlas\n",
            atlas.ninputs,
            inputs.len()
        );
        return Err(fatal(p, codes::BAD_PARM, t.as_bytes()));
    }
    if !s.exvivo {
        line(p, "freeing gibbs priors...done.");
    }
    if let Some([t1, seg]) = &s.example {
        change::example(p, &mut atlas, (t1, seg), place)?;
    }
    if let Some(name) = &s.tissue_file {
        change::tissue_file(p, &mut atlas, name, (input.tr, input.flip_angle), place)?;
    }
    input = moved(p, s, input)?;
    // the output's centre, from the input before its intensities change (§3.5)
    marks.mark("the input and the mask");
    let mut lta = match (&s.array, intensity::middle(&input, 70)) {
        (Some(array), _) => array.clone(),
        (None, Some(c)) => {
            let mut lta = p.lta_alloc(1, None)?;
            for x in lta.xforms.iter_mut().chain(&mut lta.inv_xforms) {
                [x.x0, x.y0, x.z0] = c;
            }
            lta
        }
        (None, None) => p.lta_alloc(1, Some(&input))?,
    };
    marks.mark("the output's centre");
    // the starting transform (§3.4)
    let mut l: Rows = match s.start {
        Some(m) => m,
        None => {
            line(p, "accounting for voxel sizes in initial transform");
            let g = &input.geom;
            let sizes = [g.xsize, g.ysize, g.zsize].map(f64::from);
            affine::single::scales(sizes)
        }
    };
    if s.blur != 0.0 {
        intensity::blur(&mut input, s.blur);
    }
    let extent = [input.geom.width, input.geom.height, input.geom.depth].map(|v| v as usize);
    change::insert_all(p, &mut atlas, &s.insertions, &l, extent);
    let likely = model::most_likely(&atlas);
    let near = model::Near::new(&atlas, &likely, s.unknown_spacing);
    let snapshots = (s.snapshots != 0).then(|| Snapshots {
        every: s.snapshots,
        base: base_name(out_name),
        place,
        geometry: geometry(&atlas, atlas_name),
    });
    if let Some(w) = &snapshots {
        w.target(p, &atlas, &likely, &input)?;
    }
    let ventricles = exvivo::ventricles(p, s.vent_spacing, &atlas, &likely)?;
    marks.mark("the most likely labels");
    let origin = model::centre(
        &atlas,
        extent,
        [input.geom.xsize, input.geom.ysize, input.geom.zsize],
        input.kind,
    );
    marks.mark("the atlas's centre");
    // the passes (§4.4, §4.6)
    let mut spacing = s.spacing;
    let mut align_tolerance = s.tol.unwrap_or(1e-5);
    let mut step = 0;
    let bounds = model::unknown_bounds(&atlas);
    let kind = if s.exvivo {
        Criterion::Tissues
    } else if s.robust {
        Criterion::Robust
    } else if s.by_variance {
        Criterion::Variance
    } else {
        Criterion::Mean
    };
    if s.contrast || s.samples.is_some() {
        // (FreeSurfer's program ends here, with a message for -contrast alone)
        if s.contrast {
            p.error_printf(
                codes::UNSUPPORTED,
                b"GCAfindContrastSamples: no longer supported",
            );
        } else {
            p.note(
                &FS_1387,
                "-samples writes each scale's samples (FreeSurfer first writes samples it does not have and crashes)",
            );
        }
        if p.mode().reproduce() {
            p.flush();
            return Err(End::Status(139));
        }
    }
    for pass in 0..s.scales.max(0) {
        line(p, &bounds);
        if (spacing as f32) < atlas.prior_spacing {
            p.note(
                &FS_335,
                "samples nearer to one another than the atlas's points (FreeSurfer crashes)",
            );
            if p.mode().reproduce() {
                p.flush();
                return Err(End::Status(139));
            }
        }
        let how = Thinning {
            spacing: f64::from(spacing),
            prior: s.prior,
        };
        let (thinned, text) = {
            let mut draw = || p.random_number(0.0, 1.0).unwrap_or(0.0);
            samples::thinned(&atlas, &near, how, ventricles.as_ref(), &mut draw)
        };
        marks.mark("the thinned samples");
        line(p, text);
        stars(p, 48);
        line(
            p,
            format!(
                "spacing={spacing}, using {} sample points, tol={}...",
                thinned.len(),
                f("%2.2e", align_tolerance)
            ),
        );
        stars(p, 48);
        if let Some(name) = &s.samples {
            let v = Placed::at_their_points(&atlas, &thinned, extent)
                .own_labels(extent.iter().product());
            let geometry = geometry(&atlas, atlas_name);
            let m = files::volume(p, &input, Some(&geometry), files::Voxels::Bytes(v))?;
            files::write(p, m, name, place)?;
            line(p, "samples written");
        }
        line(p, "register_mri: find_optimal_transform");
        line(
            p,
            format!(
                "find_optimal_transform: nsamples {}, passno {pass}, spacing {spacing}",
                thinned.len()
            ),
        );
        let first = value(p, kind, &atlas, &thinned, clamp, &input, &l, extent);
        if pass == 0 {
            let shown = snapshots.as_ref().filter(|w| w.every > 0);
            if let Some(w) = shown.filter(|_| !s.no_intensity_scale) {
                w.before(p, &input, &l)?;
            }
            let scales = if s.no_intensity_scale {
                vec![s.intensity_scale as f32; atlas.ninputs]
            } else {
                scale_of(p, &atlas, &likely, &input, true)?
            };
            intensity::multiply(&mut input, &scales);
            if let Some(w) = shown {
                w.after(p, (&atlas, &thinned), &input, &l)?;
            }
            if let Some(name) = &s.mean_file {
                files::mean_image(p, &atlas, &input, name, place)?;
            }
            if s.start.is_none() {
                line(p, format!("initial log_p = {}", f("%2.3f", first)));
            }
        }
        marks.mark("the intensities");
        p.flush();
        let from = (spacing, pass, first);
        let mut shown = |p: &mut Process, l: &Rows, step: i32, after: After| match &snapshots {
            None => Ok(()),
            Some(w) => {
                let what = (&atlas, &thinned);
                match after {
                    After::Translation => w.centred(p, what, &input, l, step),
                    After::Scan => w.searched(p, what, &input, l, step),
                }
            }
        };
        if kind == Criterion::Mean && atlas.ninputs == 1 {
            let spacing = f64::from(atlas.prior_spacing);
            with_voxels(&input, |v| match v {
                Voxels::Bytes(data) => {
                    let grid = Grid::new(data, extent);
                    let search = Search::new(&thinned, spacing, clamp, true, grid, origin);
                    bench(&search, &l, s.max_angle);
                    search_pass(p, s, &search, from, (&mut l, &mut step), &mut shown)
                }
                Voxels::Values(data) => {
                    let grid = Grid::new(data, extent);
                    let search = Search::new(&thinned, spacing, clamp, false, grid, origin);
                    search_pass(p, s, &search, from, (&mut l, &mut step), &mut shown)
                }
            })?;
        } else {
            let frames = intensity::frames(&input);
            let (at, mode) = (atlas.prior_spacing, p.mode());
            let judge = Judge::new(kind, &thinned, at, clamp, &frames, extent, mode);
            judge.gauss.note(p);
            let search = EveryCandidate { judge, origin };
            search_pass(p, s, &search, from, (&mut l, &mut step), &mut shown)?;
        }
        marks.mark("the search");
        // §4.7: this pass's alignment, whose result is not kept (FS-1371)
        stars(p, 47);
        line(
            p,
            format!("Computing MAP estimate using {} samples...", thinned.len()),
        );
        stars(p, 47);
        if !s.exvivo {
            let done = align(
                p,
                s,
                &atlas,
                &thinned,
                0.0,
                align_tolerance,
                &input,
                &l,
                step,
                (&log_name, place),
                snapshots.as_ref(),
            )?;
            step += done.steps;
            if snapshots.is_some() && done.transform != l {
                p.note(
                    &FS_1444,
                    "the transform of a pass with -w (FreeSurfer keeps the alignment's result it otherwise discards)",
                );
                if p.mode().reproduce() {
                    l = done.transform;
                }
            }
        }
        line(p, "Resulting transform:");
        show(p, &l);
        let after = value(p, kind, &atlas, &thinned, clamp, &input, &l, extent);
        line(
            p,
            format!(
                "\npass {}, spacing {spacing}: log(p) = {} (old={})",
                pass + 1,
                // (in single precision here, whatever the search keeps: observed)
                f("%2.3f", f64::from(after as f32)),
                f("%2.3f", f64::from(first as f32))
            ),
        );
        spacing /= 2;
        align_tolerance *= 10.0;
    }
    marks.mark("the pass's alignment");
    step += 2;
    // the last alignment, over every sample
    let (all, without) = samples::every(&atlas, &likely, &near);
    marks.mark("every sample");
    if without > 0 {
        stars(p, 38);
        line(p, format!("those with gc cannot be found = {without}"));
        stars(p, 38);
    }
    if let Some(w) = &snapshots {
        w.every_sample(p, (&atlas, &all), &input, &l, step - 1)?;
    }
    if s.exvivo {
        exvivo::update(p, s, &mut atlas, &input, &l)?;
        crate::options::write_atlas(p, &atlas, b"exvivo.gca", place);
    }
    line(p, "transform before final EM align:");
    show(p, &l);
    line(p, "");
    stars(p, 50);
    line(p, " EM alignment process ...");
    line(
        p,
        format!(
            " Computing final MAP estimate using {} samples. ",
            all.len()
        ),
    );
    stars(p, 50);
    let done = align(
        p,
        s,
        &atlas,
        &all,
        clamp,
        1e-7,
        &input,
        &l,
        step,
        (&log_name, place),
        snapshots.as_ref(),
    )?;
    marks.mark("the last alignment");
    l = done.transform;
    if let Some(w) = &snapshots {
        w.last(p, &input, &l, step + done.steps)?;
    }
    line(p, "final transform:");
    show(p, &l);
    line(p, "");
    // the output (§3.5)
    named(p, "writing output transformation to ", out_name, "...");
    lta.kind = lta_type::LINEAR_VOX_TO_VOX;
    if let Some(x) = lta.xforms.first_mut() {
        x.m_l = Some(matrix(&l));
        x.kind = lta_type::LINEAR_VOX_TO_VOX;
        x.src = input.geom.clone();
        x.src.fname = inputs[0].clone();
        x.src.valid = 1;
        x.dst = geometry(&atlas, atlas_name);
    }
    let by_name = out_name.to_ascii_lowercase().ends_with(b"xfm");
    if by_name {
        l = to_ras(p, &mut lta, &input, &atlas)?;
    }
    let mut status = 0;
    let mut to = Beside(place, FileOutputs::default());
    if p.lta_write_to(&lta, out_name, &mut to)? != 0 {
        p.note(
            &FS_1488,
            "an output that cannot be written ends with status 1 (FreeSurfer: 0)",
        );
        status = i32::from(!p.mode().reproduce());
    }
    if by_name {
        line(p, "converting xform back to voxel...");
    }
    if s.placed_samples.is_some() || s.norm.is_some() {
        let mut placed = Placed::new(&atlas, &all, &l, extent);
        if let Some(name) = &s.placed_samples {
            placed_samples(p, &placed, &input, (name, out_name), &lta, place)?;
        }
        if let Some(output) = &s.norm {
            let how = files::Normalisation {
                output,
                samples: s.norm_samples.as_deref(),
                points: s.control_points.as_deref(),
                share: s.share,
                searched: s.scales > 0,
            };
            files::normalise(p, &how, &mut placed, &mut input, &l, place)?;
        }
    }
    marks.mark("the output");
    let seconds = start.elapsed().as_secs_f64();
    let peak = p.vm_peak();
    line(p, format!("#VMPC# mri_em_register VmPeak  {peak}"));
    line(
        p,
        format!(
            "FSRUNTIME@ mri_em_register {} hours {threads} threads",
            f("%7.4f", seconds / 3600.0)
        ),
    );
    took(p, "registration", start);
    Ok(status)
}

/// The inputs, each with its masks (§3.1, §3.2), as the frames of one volume of the first's type, and
/// their sequences as their files give them.
fn read_inputs(
    p: &mut Process,
    s: &Settings,
    names: &[Vec<u8>],
    place: &Place,
) -> Result<(Mri, Vec<flash::Sequence>), End> {
    let read = |p: &mut Process, name: &[u8]| -> Result<Option<Mri>, End> {
        let there = file_name(name, place);
        Ok(p.mri_read(&there, larmorx_fs_core::io::ftype::UNKNOWN, true)?)
    };
    let mut volume: Option<Mri> = None;
    let mut sequences = Vec::with_capacity(names.len());
    for name in names {
        named(p, "reading '", name, "'...");
        let Some(mut v) = read(p, name)? else {
            p.errno = 0;
            return Err(cannot_open(p, "input volume", name));
        };
        sequences.push([f64::from(v.tr), v.flip_angle, f64::from(v.te)]);
        // (the first image of a file of several)
        if v.nframes > 1 {
            if let Some(b) = &mut v.voxels {
                b.truncate(b.len() / v.nframes as usize);
            }
            v.nframes = 1;
        }
        if let Some(mask_name) = &s.mask {
            let Some(mask) = read(p, mask_name)? else {
                p.errno = 0;
                return Err(cannot_open(p, "mask volume", mask_name));
            };
            for _ in 0..5 {
                line(p, "MRImask(): AllowDiffGeom = 1");
            }
            masked(&mut v, &mask);
        }
        if let Some((t2_name, aparc_name, threshold)) = &s.t2 {
            let Some(t2) = read(p, t2_name)? else {
                p.errno = 0;
                p.note(
                    &FS_1380,
                    "the T2 volume's name in its message (FreeSurfer's is the mask's)",
                );
                let told = if p.mode().reproduce() {
                    s.mask.as_deref().unwrap_or(b"(null)")
                } else {
                    t2_name
                };
                return Err(cannot_open(p, "T2 mask volume", told));
            };
            let aparc = match aparc_name {
                Some(name) => {
                    let Some(m) = read(p, name)? else {
                        p.errno = 0;
                        return Err(cannot_open(p, "aparc+aseg volume", name));
                    };
                    Some(m)
                }
                None => None,
            };
            if let Some(status) =
                crate::t2mask::mask(p, &mut v, &t2, aparc.as_ref(), *threshold, true)?
            {
                return Err(End::Status(status));
            }
        }
        match &mut volume {
            None => volume = Some(v),
            Some(all) => {
                let bytes = all.voxels.get_or_insert_default();
                if v.kind == all.kind {
                    bytes.extend_from_slice(v.voxels.as_deref().unwrap_or(&[]));
                } else {
                    for x in intensity::values(&v) {
                        intensity::store(bytes, x, all.kind);
                    }
                }
                all.nframes += 1;
            }
        }
    }
    let Some(mut all) = volume else {
        return Err(End::Status(1));
    };
    if let Some(v) = s.alpha {
        all.flip_angle = v;
    }
    if let Some(v) = s.tr {
        all.tr = v as f32;
    }
    if let Some(v) = s.te {
        all.te = v as f32;
    }
    Ok((all, sequences))
}

/// The input's scales on the atlas (§4.3), or the end of the program.
fn scale_of(
    p: &mut Process,
    atlas: &Atlas,
    likely: &[u32],
    input: &Mri,
    masked: bool,
) -> Result<Vec<f32>, End> {
    match intensity::scale(p, atlas, likely, input, masked)? {
        Ok(v) => Ok(v),
        Err(status) => {
            p.flush();
            Err(End::Status(status))
        }
    }
}

/// The input multiplied by its scales on the atlas.
pub fn scaled_to(p: &mut Process, atlas: &Atlas, input: &mut Mri, masked: bool) -> Result<(), End> {
    let likely = model::most_likely(atlas);
    let scales = scale_of(p, atlas, &likely, input, masked)?;
    intensity::multiply(input, &scales);
    Ok(())
}

/// An atlas of tissue parameters or of FLASH images brought to the inputs' sequences (the options
/// spec's §2a), any other as it is.
fn to_the_inputs(
    p: &mut Process,
    s: &Settings,
    mut atlas: Atlas,
    input: &mut Mri,
    sequences: &[flash::Sequence],
) -> Result<Atlas, End> {
    let parameters = s.flash || atlas.kind == flash::KIND_PARAMETERS;
    if !parameters && atlas.kind != flash::KIND_FLASH {
        return Ok(atlas);
    }
    if parameters {
        let n = sequences.len();
        line(
            p,
            format!("mapping GCA into {n}-dimensional FLASH space..."),
        );
        atlas = flash::from_parameters(p, &atlas, sequences, s.shown, flash::Triangle::Upper)?;
        let text = model::add_to_variances(&mut atlas, 1.0);
        line(p, text);
        for t in model::repair_variances(&mut atlas) {
            line(p, t);
        }
    } else if !s.nomap && !flash::same(&atlas, sequences) {
        line(p, "GCAcreateFLASHGCAfromFlashGCA...");
        atlas = flash::from_flash(p, &atlas, sequences, flash::Triangle::Upper)?;
        for t in model::repair_variances(&mut atlas) {
            line(p, t);
        }
    }
    if atlas.ninputs != input.nframes.max(1) as usize {
        p.errno = 0;
        let t = format!(
            "mri_em_register: must specify {} inputs, not {} for this atlas\n",
            atlas.ninputs, input.nframes
        );
        return Err(fatal(p, codes::BAD_PARM, t.as_bytes()));
    }
    if parameters && atlas.ninputs > 1 {
        flash::unit_means(&mut atlas);
        p.mri_normalize_sequence(input, 100.0)?;
    } else {
        scaled_to(p, &atlas, input, true)?;
    }
    if s.novar {
        for t in crate::model::regularize_covariances(&mut atlas, 1.0) {
            line(p, t);
        }
    }
    Ok(atlas)
}

/// The input moved (`-d`) and turned (`-r`: about z, then x, then y).
fn moved(p: &mut Process, s: &Settings, mut input: Mri) -> Result<Mri, End> {
    if input.nframes > 1 && s.moves.iter().chain(&s.turns).any(|&v| v != 0.0) {
        p.note(
            &FS_337,
            "-d and -r with several inputs move them all (FreeSurfer empties all but the first)",
        );
        if !p.mode().reproduce() {
            let mut bytes = Vec::new();
            for (k, one) in intensity::split(p, &input)?.into_iter().enumerate() {
                let one = moved_one(p, s, one, k == 0)?;
                bytes.extend(one.voxels.unwrap_or_default());
            }
            input.voxels = Some(bytes);
            input.geom.ras_good_flag = 0;
            return Ok(input);
        }
    }
    moved_one(p, s, input, true)
}

/// One volume moved and turned, its lines printed when `said`.
fn moved_one(p: &mut Process, s: &Settings, mut input: Mri, said: bool) -> Result<Mri, End> {
    let line = |p: &mut Process, text: String| {
        if said {
            line(p, text);
        }
    };
    let some = |v: f64| v.abs() >= f64::from(f32::EPSILON);
    let new = |v: VolOut, old: Mri| match v {
        VolOut::New(m) => m,
        _ => old,
    };
    let [dx, dy, dz] = s.moves;
    if s.moves.iter().any(|&v| some(v)) {
        line(
            p,
            format!(
                "translating second volume by ({}, {}, {})",
                f("%2.1f", dx),
                f("%2.1f", dy),
                f("%2.1f", dz)
            ),
        );
        let v = p.mri_translate(&mut input, Dst::New, dx, dy, dz)?;
        input = new(v, input);
    }
    for (a, name) in [(2, 'Z'), (0, 'X'), (1, 'Y')] {
        let degrees = s.turns[a] as f32;
        if !some(f64::from(degrees)) {
            continue;
        }
        line(
            p,
            format!(
                "rotating second volume by {} degrees around {name} axis",
                f("%2.1f", f64::from(degrees))
            ),
        );
        let angle = f64::from(degrees).to_radians() as f32;
        let v = p.mri_rotate_axis(&mut input, Dst::New, angle, a as i32)?;
        input = new(v, input);
    }
    Ok(input)
}

/// The output's transform made one between the volumes' world coordinates, its lines printed; the
/// transform between their voxels as it comes back from there.
fn to_ras(p: &mut Process, lta: &mut Lta, input: &Mri, atlas: &Atlas) -> Result<Rows, End> {
    line(p, "converting xform to RAS...");
    line(p, "initial:");
    let shown = lta.xforms[0].m_l.clone();
    p.matrix_print(Some(false), shown.as_ref(), 5);
    let g = geometry(atlas, b"");
    let template = p.mri_from_vol_geom(&g, types::UCHAR, 1, true)?;
    p.lta_voxel_to_ras_xform(lta, Some(input), Some(&template))?;
    line(p, "final:");
    let shown = lta.xforms[0].m_l.clone();
    p.matrix_print(Some(false), shown.as_ref(), 5);
    let mut back = lta.clone();
    p.lta_ras_to_voxel_xform(&mut back, Some(input), Some(&template))?;
    let mut l = affine::single::IDENTITY;
    if let Some(m) = &back.xforms[0].m_l {
        for (r, row) in l.iter_mut().enumerate() {
            for (c, v) in row.iter_mut().enumerate() {
                *v = m.at(r as i32 + 1, c as i32 + 1);
            }
        }
    }
    Ok(l)
}

/// `-fsamples`: the samples' labels and their posteriors on the input's grid.
fn placed_samples(
    p: &mut Process,
    placed: &Placed<'_>,
    input: &Mri,
    (name, out_name): (&[u8], &[u8]),
    lta: &Lta,
    place: &Place,
) -> Result<(), End> {
    let mut values = base_name(out_name);
    values.extend_from_slice(b".pvals.mgz");
    let text = [
        b"writing transformed samples to ".as_slice(),
        name,
        b" and pvals to ",
        &values,
        b"...",
    ]
    .concat();
    line(p, text);
    let frames = intensity::frames(input);
    let v = placed.own_labels(frames[0].len());
    let m = files::volume(p, input, None, files::Voxels::Bytes(v))?;
    named(p, "writing samples to ", name, "");
    files::write(p, m, name, place)?;
    line(p, "samples written");
    let gauss = Gaussians::new(placed.samples, p.mode().reproduce());
    let v = placed.posteriors(&frames, &gauss);
    let there = lta.xforms.first().map(|x| x.dst.clone());
    let m = files::volume(p, input, there.as_ref(), files::Voxels::Reals(vec![v]))?;
    named(p, "writing sample pvals to ", &values, "");
    files::write(p, m, &values, place)?;
    Ok(())
}

/// The atlas's geometry for the output's `dst` block.
fn geometry(atlas: &Atlas, name: &[u8]) -> larmorx_fs_core::mri::geom::VolGeom {
    let g = &atlas.geometry;
    larmorx_fs_core::mri::geom::VolGeom {
        valid: 1,
        width: g.width,
        height: g.height,
        depth: g.depth,
        xsize: g.sizes[0],
        ysize: g.sizes[1],
        zsize: g.sizes[2],
        x: g.cosines[0],
        y: g.cosines[1],
        z: g.cosines[2],
        c: g.centre,
        fname: name.to_vec(),
        ..Default::default()
    }
}

/// §3.2: every input voxel whose mask voxel is below 5 becomes 0 (a mask of another extent changes
/// nothing).
fn masked(v: &mut Mri, mask: &Mri) {
    use rayon::prelude::*;
    let g = |m: &Mri| [m.geom.width, m.geom.height, m.geom.depth];
    if g(v) != g(mask) {
        return;
    }
    let size = v.bytes_per_vox as usize;
    let Some(data) = v.voxels.as_deref_mut() else {
        return;
    };
    if mask.kind == types::UCHAR && size == 1 {
        let m = mask.voxels.as_deref().unwrap_or(&[]);
        data.par_chunks_mut(1 << 16)
            .zip(m.par_chunks(1 << 16))
            .for_each(|(d, m)| {
                for (d, &m) in d.iter_mut().zip(m) {
                    *d = if m < 5 { 0 } else { *d };
                }
            });
        return;
    }
    let m = intensity::values(mask);
    for (d, &m) in data.chunks_mut(size).zip(&m) {
        if m < 5.0 {
            d.fill(0);
        }
    }
}

/// The input's first frame as the search reads it.
enum Voxels<'a> {
    Bytes(&'a [u8]),
    Values(&'a [f32]),
}

fn with_voxels<T>(m: &Mri, f: impl FnOnce(Voxels<'_>) -> T) -> T {
    if m.kind == types::UCHAR {
        f(Voxels::Bytes(m.voxels.as_deref().unwrap_or(&[])))
    } else {
        f(Voxels::Values(&intensity::values(m)))
    }
}

/// The criterion of `l` over `set`.
#[allow(clippy::too_many_arguments)]
fn value(
    p: &Process,
    kind: Criterion,
    atlas: &Atlas,
    set: &Samples,
    clamp: f64,
    input: &Mri,
    l: &Rows,
    extent: [usize; 3],
) -> f64 {
    let Some(m) = affine::single::inverse(l) else {
        return f64::NEG_INFINITY;
    };
    if kind != Criterion::Mean || atlas.ninputs > 1 {
        let frames = intensity::frames(input);
        let (at, mode) = (atlas.prior_spacing, p.mode());
        let judge = Judge::new(kind, set, at, clamp, &frames, extent, mode);
        return judge.value(&m, &mut Vec::new());
    }
    let exact = Single::new(set, f64::from(atlas.prior_spacing), clamp);
    f64::from(with_voxels(input, |v| match v {
        Voxels::Bytes(data) => exact.value(Grid::new(data, extent), &m),
        Voxels::Values(data) => exact.value(Grid::new(data, extent), &m),
    }))
}

/// What a snapshot of the search is taken after.
enum After {
    Translation,
    Scan,
}

/// One pass's search (§4.6), its lines printed; `l` becomes the best transform.
#[allow(clippy::type_complexity)]
fn search_pass(
    p: &mut Process,
    s: &Settings,
    search: &dyn Finder,
    (spacing, pass, first): (i32, i32, f64),
    (l, step): (&mut Rows, &mut i32),
    shown: &mut dyn FnMut(&mut Process, &Rows, i32, After) -> Result<(), Stop>,
) -> Result<(), End> {
    let mut now = search.value(l);
    if pass == 0 && s.start.is_none() {
        stars(p, 48);
        line(p, "First Search limited to translation only.");
        stars(p, 48);
        let mut range = (-200.0, 200.0);
        for _ in 0..8 {
            let mut by = [0.0; 3];
            if let Some((moved, better, v)) = search.translate(l, range, 19, now) {
                (by, *l, now) = (moved, better, v);
            }
            line(
                p,
                format!(
                    "max log p = {} @ ({}, {}, {})",
                    f("%12.6f", now),
                    f("%4.3f", by[0]),
                    f("%4.3f", by[1]),
                    f("%4.3f", by[2])
                ),
            );
            range = halved(range);
        }
        line(
            p,
            format!(
                "Found translation: ({}, {}, {}): log p = {}",
                f("%2.1f", f64::from(l[0][3])),
                f("%2.1f", f64::from(l[1][3])),
                f("%2.1f", f64::from(l[2][3])),
                f("%4.3f", now)
            ),
        );
        *step += 1;
        shown(p, l, *step, After::Translation)?;
    }
    let tolerance = s.tol.unwrap_or(0.001);
    let least = if spacing >= 8 { 0.025 } else { 0.1 };
    let scale_steps = s.scale_steps.unwrap_or(if spacing >= 16 { 5 } else { 3 });
    let (mut k, mut reach) = (1.0f64, s.max_scale);
    let (mut divisions, mut good, mut done) = (0, true, false);
    // the scans that found nothing better: the same scan around the same transform needs no second look
    let mut without: Vec<(Rows, Ranges)> = Vec::new();
    // (with a starting transform the first call's gain is over the criterion before the intensities were
    // scaled, though its candidates are held against the one after: observed)
    let mut held = if pass == 0 && s.start.is_some() {
        first
    } else {
        now
    };
    for iteration in 0.. {
        let since = Instant::now();
        let old = held;
        stars(p, 40);
        line(
            p,
            format!("Nine parameter search.  iteration {iteration} nscales = {divisions} ..."),
        );
        stars(p, 40);
        p.flush();
        let angle = s.max_angle * k;
        let shift = k * f64::from(spacing) / 16.0 * s.trans;
        let scales = if s.rigid {
            (1.0, 1.0)
        } else {
            (1.0 - reach, 1.0 + reach)
        };
        let mut r = Ranges {
            scale: scales,
            angle: (-angle, angle),
            shift: (-shift, shift),
            scale_steps,
            angle_steps: s.angle_steps,
            shift_steps: 3,
        };
        for _ in 0..2 {
            if !without.contains(&(*l, r)) {
                let mut say = |t: String| line(p, t);
                match search.scan(l, &r, now, &mut say) {
                    Some((better, v)) => (*l, now) = (better, v),
                    None => without.push((*l, r)),
                }
            }
            r = r.halved();
        }
        *step += 1;
        shown(p, l, *step, After::Scan)?;
        held = now;
        let new = now;
        let least_good = old + (tolerance * old).abs();
        line(
            p,
            format!(
                "Result so far: scale {}: max_log_p={}, old_max_log_p ={} (thresh={})",
                f("%2.3f", k),
                f("%2.3f", new),
                f("%2.3f", old),
                f("%2.1f", least_good)
            ),
        );
        show(p, l);
        if new.is_nan() {
            p.note(
                &FS_1394,
                "a criterion that is not a number: a call of the search without improvement (FreeSurfer's never ends)",
            );
            if p.mode().reproduce() {
                p.flush();
                p.put_err(b"mri_em_register: the search's criterion is not a number (FreeSurfer's search never ends)\n");
                return Err(End::Status(1));
            }
        }
        if new < least_good || new.is_nan() {
            k *= 0.25;
            if k < least {
                line(p, format!("min search scale {} reached", f("%f", least)));
                break;
            }
            reach *= k;
            done = !good;
            good = false;
            divisions += 1;
            line(p, format!("reducing scale to {}", f("%2.4f", k)));
        } else {
            good = true;
        }
        took(p, "iteration", since);
        p.flush();
        // (`-scales`' number is also how many divisions end the search when nothing was found between the
        // last two: observed; with 1 or with 3 and more the least scale ends it first)
        if divisions == s.scales && done {
            // (the log's steps count one more than after the least scale)
            *step += 1;
            break;
        }
    }
    Ok(())
}

/// A diagnostic (`LARMORX_EMREG_BENCH=<n>`): the least time of `n` scans of each of three sizes, on
/// standard error, around the transform whose twelve numbers are in `LARMORX_EMREG_AT`; the program
/// ends there.
fn bench(search: &dyn Finder, l: &Rows, max_angle: f64) {
    let Some(n) = crate::diag::text("LARMORX_EMREG_BENCH").and_then(|v| v.parse::<usize>().ok())
    else {
        return;
    };
    let mut l = *l;
    let at = crate::diag::text("LARMORX_EMREG_AT").unwrap_or_default();
    let at = at.split_whitespace().filter_map(|v| v.parse().ok());
    l.as_flattened_mut()
        .iter_mut()
        .zip(at)
        .for_each(|(v, a)| *v = a);
    let now = search.value(&l);
    for (k, e) in [(1.0, 0.15), (0.25, 0.0375), (0.0625, 0.0023)] {
        let r = Ranges {
            scale: (1.0 - e, 1.0 + e),
            angle: (-max_angle * k, max_angle * k),
            shift: (-15.0 * k, 15.0 * k),
            scale_steps: 3,
            angle_steps: 5,
            shift_steps: 3,
        };
        let (mut least, mut found) = (f64::INFINITY, None);
        for _ in 0..n {
            let since = Instant::now();
            found = search.scan(&l, &r, now, &mut |_| ());
            least = least.min(since.elapsed().as_secs_f64());
        }
        let best = found.map(|f| f.1);
        eprintln!(
            "BENCH k {k} least {:.1} ms best {best:?} from {now}",
            least * 1e3
        );
    }
    std::process::exit(0);
}

/// One alignment (§4.7) with its lines and the log's (§3.6).
#[allow(clippy::too_many_arguments)]
fn align(
    p: &mut Process,
    s: &Settings,
    atlas: &Atlas,
    set: &Samples,
    clamp: f64,
    tolerance: f64,
    input: &Mri,
    l: &Rows,
    step: i32,
    (log_name, place): (&[u8], &Place),
    snapshots: Option<&Snapshots<'_>>,
) -> Result<Aligned, End> {
    let mut shown = |p: &mut Process, l: &Rows, (step, count): (i32, i32)| match snapshots {
        Some(w) if w.every > 0 && count % w.every == 0 => {
            w.aligning(p, (atlas, set), input, l, step)
        }
        _ => Ok(()),
    };
    line(
        p,
        format!(
            "dt = {}, momentum={}, tol={}",
            f("%2.2e", s.dt),
            f("%2.2f", s.momentum),
            f("%2.2e", tolerance)
        ),
    );
    line(p, s.weights.lines(true));
    let mut log = match std::fs::File::options()
        .append(true)
        .create(true)
        .open(place.path(log_name))
    {
        Ok(f) => f,
        Err(e) => {
            p.errno = e.raw_os_error().unwrap_or(2);
            let mut m = b"mri_em_register: could not open log file ".to_vec();
            m.extend_from_slice(log_name);
            return Err(fatal(p, codes::NO_FILE, &m));
        }
    };
    let mut text = format!(
        "dt={}, momentum={}, tol={}, niteratons={}\n{}\naligning input volume to GCA.\n",
        f("%2.2e", s.dt),
        f("%2.2f", s.momentum),
        f("%2.2e", tolerance),
        s.iterations,
        s.weights.lines(false)
    );
    // (a log that cannot be written any more is no reason to lose the registration)
    let _ = log.write_all(std::mem::take(&mut text).as_bytes());
    line(p, "Aligning input volume to GCA...");
    line(p, "Transform matrix");
    show(p, l);
    line(p, format!("nsamples {}", set.len()));
    let g = &input.geom;
    let extent = [g.width, g.height, g.depth].map(|v| v as usize);
    let sizes = [g.xsize, g.ysize, g.zsize];
    let outside = input.outside_val as f32;
    let dt = s.dt * s.weights.intensity;
    let done = if atlas.ninputs > 1 {
        if p.mode().reproduce() && set.any_singular() {
            // (FS-2325: an inserted structure's class; a density too small for a number has left its error number)
            p.errno = crate::careg::forms::ERANGE;
            return Err(fatal(p, codes::BAD_PARM, b"singular covariance matrix!"));
        }
        let frames = intensity::frames(input);
        let (at, mode) = (atlas.prior_spacing, p.mode());
        let judge = &Judge::new(Criterion::Mean, set, at, clamp, &frames, extent, mode);
        Several {
            atlas,
            samples: set,
            judge,
            sizes,
            outside,
            tolerance,
            dt,
            rigid: s.rigid,
        }
        .run(p, l, step, &mut shown)?
    } else {
        let run = Alignment {
            atlas,
            samples: set,
            exact: &Single::new(set, f64::from(atlas.prior_spacing), clamp),
            sizes,
            outside,
            tolerance,
            dt,
            classes: &Classes::new(atlas, set, s.exvivo),
            rigid: s.rigid,
        };
        with_voxels(input, |v| match v {
            Voxels::Bytes(data) => run.run(p, Grid::new(data, extent), l, step, &mut shown),
            Voxels::Values(data) => run.run(p, Grid::new(data, extent), l, step, &mut shown),
        })?
    };
    let Some(done) = done else {
        // the C library's last failure is an exponential that became 0
        p.errno = 34;
        return Err(fatal(
            p,
            codes::BAD_PARM,
            b"TransformInvert: xform noninvertible",
        ));
    };
    for t in &done.log {
        text.push_str(t);
        text.push('\n');
    }
    let _ = log.write_all(text.as_bytes());
    Ok(done)
}
